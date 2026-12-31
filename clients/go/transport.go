package eoka

import (
	"bufio"
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"reflect"
	"strings"
	"sync"
	"sync/atomic"
	"time"
	"unicode/utf8"
)

const maxMessageBytes = 32 * 1024 * 1024
const maxInFlight = 128
const maxTextSearchDepth = 64
const defaultCallTimeout = 120 * time.Second
const cancelRequestTimeout = 5 * time.Second

// ErrClosed matches every error from a session that has ended: after Close,
// or when eoka-server exited or sent a malformed reply. Start a new Browser.
var ErrClosed = errors.New("eoka: session closed")

type transportFailure struct {
	err error
}

func (e *transportFailure) Error() string {
	return e.err.Error()
}

func (e *transportFailure) Unwrap() error {
	return e.err
}

func (e *transportFailure) Is(target error) bool {
	return target == ErrClosed || target == ClassTransport || target == CodeSessionClosed
}

type notSent struct {
	err error
}

func (e *notSent) Error() string {
	return e.err.Error()
}

func (e *notSent) Unwrap() error {
	return e.err
}

type rpcRequest struct {
	ID     int64  `json:"id"`
	Method string `json:"method"`
	Params any    `json:"params"`
}

type rpcError struct {
	Code    ErrorClass      `json:"code"`
	Message string          `json:"message"`
	Data    json.RawMessage `json:"data,omitempty"`
}

type rpcResponse struct {
	ID     int64           `json:"id"`
	Result json.RawMessage `json:"result,omitempty"`
	Error  *rpcError       `json:"error,omitempty"`
}

type pendingCall struct {
	response chan *rpcResponse
	sent     bool
}

type queuedRequest struct {
	id   int64
	call *pendingCall
	data []byte
}

type transport struct {
	w      io.WriteCloser
	r      *bufio.Reader
	reader io.Closer

	mu            sync.Mutex
	pending       map[int64]*pendingCall
	abandoned     map[int64]struct{}
	closeErr      error
	messageLimit  int
	inFlightLimit int
	slotFreed     chan struct{}
	methods       map[string]bool
	capabilities  map[string]bool

	defaultTimeout time.Duration
	loseReply      func(method string) bool

	nextID atomic.Int64
	writes chan queuedRequest
	done   chan struct{}
}

func newTransport(w io.WriteCloser, r io.Reader) *transport {
	t := &transport{
		w:              w,
		r:              bufio.NewReaderSize(r, 256*1024),
		pending:        make(map[int64]*pendingCall),
		abandoned:      make(map[int64]struct{}),
		messageLimit:   maxMessageBytes,
		inFlightLimit:  maxInFlight,
		slotFreed:      make(chan struct{}, 1),
		defaultTimeout: defaultCallTimeout,
		writes:         make(chan queuedRequest, maxInFlight+1),
		done:           make(chan struct{}),
	}
	t.reader, _ = r.(io.Closer)
	go t.writeLoop()
	return t
}

func (t *transport) readLoop() {
	for {
		var line []byte
		for {
			part, err := t.r.ReadSlice('\n')
			t.mu.Lock()
			limit := t.messageLimit
			t.mu.Unlock()
			payload := part
			if err == nil {
				payload = part[:len(part)-1]
			}
			if len(line)+len(payload) > limit {
				t.fail(codedError(CodeMessageTooLarge, "response exceeds negotiated message limit"))
				return
			}
			line = append(line, payload...)
			if err == bufio.ErrBufferFull {
				continue
			}
			if err != nil {
				if len(line) != 0 {
					t.fail(fmt.Errorf("eoka: incomplete response from eoka-server: %w", err))
				} else {
					t.fail(fmt.Errorf("eoka: reading from eoka-server: %w", err))
				}
				return
			}
			if !t.handleLine(line) {
				return
			}
			break
		}
	}
}

func (t *transport) handleLine(line []byte) bool {
	var envelope map[string]json.RawMessage
	if !utf8.Valid(line) {
		t.fail(errors.New("eoka: invalid UTF-8 response from eoka-server"))
		return false
	}
	if err := json.Unmarshal(line, &envelope); err != nil || envelope == nil {
		t.fail(errors.New("eoka: malformed response from eoka-server"))
		return false
	}
	var resp rpcResponse
	if err := json.Unmarshal(envelope["id"], &resp.ID); err != nil || resp.ID <= 0 {
		t.fail(errors.New("eoka: invalid response ID from eoka-server"))
		return false
	}
	result, hasResult := envelope["result"]
	errorData, hasError := envelope["error"]
	if hasResult == hasError {
		t.fail(errors.New("eoka: response must contain exactly one result or error"))
		return false
	}
	if hasError {
		var fields map[string]json.RawMessage
		if err := json.Unmarshal(errorData, &fields); err != nil || fields == nil || fields["code"] == nil || fields["message"] == nil || bytes.Equal(fields["message"], []byte("null")) {
			t.fail(errors.New("eoka: malformed error from eoka-server"))
			return false
		}
		if err := json.Unmarshal(errorData, &resp.Error); err != nil || resp.Error == nil || resp.Error.Code == "" {
			t.fail(errors.New("eoka: malformed error from eoka-server"))
			return false
		}
	} else {
		resp.Result = result
	}

	t.mu.Lock()
	call, ok := t.pending[resp.ID]
	if ok && call.sent {
		delete(t.pending, resp.ID)
		t.wakeNextLocked()
		call.response <- &resp
		t.mu.Unlock()
		return true
	}
	if _, cancelled := t.abandoned[resp.ID]; cancelled {
		delete(t.abandoned, resp.ID)
		t.wakeNextLocked()
		t.mu.Unlock()
		return true
	}
	t.mu.Unlock()
	t.fail(fmt.Errorf("eoka: unknown or duplicate response ID %d", resp.ID))
	return false
}

func (t *transport) writeLoop() {
	for {
		select {
		case <-t.done:
			return
		case request := <-t.writes:
			t.mu.Lock()
			if t.pending[request.id] != request.call {
				t.mu.Unlock()
				continue
			}
			request.call.sent = true
			t.mu.Unlock()
			if _, err := t.w.Write(request.data); err != nil {
				t.fail(fmt.Errorf("eoka: writing request to eoka-server: %w", err))
				return
			}
		}
	}
}

func (t *transport) fail(err error) {
	t.mu.Lock()
	if t.closeErr != nil {
		t.mu.Unlock()
		return
	}
	var coded *Error
	if !errors.As(err, &coded) {
		err = sdkError(ClassTransport, CodeSessionClosed, err, "the eoka-server session ended")
	}
	t.closeErr = &transportFailure{err: err}
	close(t.done)
	for id, call := range t.pending {
		close(call.response)
		delete(t.pending, id)
	}
	clear(t.abandoned)
	t.mu.Unlock()
	_ = t.w.Close()
	if t.reader != nil {
		_ = t.reader.Close()
	}
}

func (t *transport) closed() error {
	t.mu.Lock()
	defer t.mu.Unlock()
	return t.closeErr
}

func (t *transport) shutdown() {
	t.fail(ErrClosed)
}

func (t *transport) requireCapability(capability string) error {
	t.mu.Lock()
	defer t.mu.Unlock()
	if !t.capabilities[capability] {
		return &notSent{codedError(CodeCapabilityUnavailable, "server does not advertise "+capability)}
	}
	return nil
}

func (t *transport) call(ctx context.Context, method string, params any, result any) error {
	if _, bounded := ctx.Deadline(); !bounded && method != "server.shutdown" && method != "browser.close" && t.defaultTimeout > 0 {
		limit := t.defaultTimeout
		if wait := requestedServerWait(method, params); wait > 0 {
			limit = max(limit, wait+serverGrace)
		}
		var cancel context.CancelFunc
		ctx, cancel = context.WithTimeoutCause(ctx, limit, &deadlineError{what: method, limit: limit})
		defer cancel()
	}
	return t.dispatch(ctx, method, params, result)
}

func (t *transport) dispatch(ctx context.Context, method string, params any, result any) error {
	if ctx.Err() != nil {
		return &notSent{contextError(ctx)}
	}
	t.mu.Lock()
	if t.closeErr != nil {
		err := t.closeErr
		t.mu.Unlock()
		return &notSent{err}
	}
	if t.methods != nil && !t.methods[method] {
		t.mu.Unlock()
		return &notSent{codedError(CodeUnknownMethod, "server does not advertise "+method)}
	}
	for len(t.pending)+len(t.abandoned) >= t.inFlightLimit && method != "server.shutdown" {
		t.mu.Unlock()
		select {
		case <-t.slotFreed:
		case <-t.done:
			return &notSent{t.closed()}
		case <-ctx.Done():
			return &notSent{contextError(ctx)}
		}
		t.mu.Lock()
		if t.closeErr != nil {
			err := t.closeErr
			t.mu.Unlock()
			return &notSent{err}
		}
	}
	id := t.nextID.Add(1)
	call := &pendingCall{response: make(chan *rpcResponse, 1)}
	t.pending[id] = call
	t.wakeNextLocked()
	limit := t.messageLimit
	t.mu.Unlock()

	data, err := json.Marshal(rpcRequest{ID: id, Method: method, Params: params})
	if err == nil && len(data) > limit {
		err = codedError(CodeMessageTooLarge, fmt.Sprintf("the %s request exceeds the negotiated message limit of %d bytes", method, limit))
	}
	if err == nil && replacedInvalidUTF8(params, data) {
		err = codedError(CodeInvalidParams, fmt.Sprintf("the %s request holds text that is not valid UTF-8; convert it to UTF-8 first", method))
	}
	if err != nil {
		t.mu.Lock()
		delete(t.pending, id)
		t.wakeNextLocked()
		t.mu.Unlock()
		var coded *Error
		if errors.As(err, &coded) {
			return &notSent{coded}
		}
		return &notSent{sdkError(ClassInvalidParams, CodeInvalidParams, err, "encoding the %s request", method)}
	}
	data = append(data, '\n')
	select {
	case t.writes <- queuedRequest{id: id, call: call, data: data}:
	case <-t.done:
		return &notSent{t.closed()}
	case <-ctx.Done():
		t.abandon(id, call)
		return &notSent{contextError(ctx)}
	}

	select {
	case resp, ok := <-call.response:
		if !ok {
			return t.closed()
		}
		if t.loseReply != nil && t.loseReply(method) {
			<-ctx.Done()
			return contextError(ctx)
		}
		if resp.Error != nil {
			return serverError(resp.Error.Code, resp.Error.Message, resp.Error.Data)
		}
		if result != nil {
			if err := json.Unmarshal(resp.Result, result); err != nil {
				return sdkError(ClassProtocol, CodeDecodeFailed, err, "decoding the %s result", method)
			}
		}
		return nil
	case <-ctx.Done():
		if t.abandon(id, call) {
			t.cancelOnServer(id, method)
		}
		return contextError(ctx)
	}
}

func replacedInvalidUTF8(params any, encoded []byte) bool {
	if !bytes.Contains(encoded, []byte("\uFFFD")) && !bytes.Contains(encoded, []byte(`\ufffd`)) {
		return false
	}
	return holdsInvalidUTF8(reflect.ValueOf(params), 0)
}

func holdsInvalidUTF8(value reflect.Value, depth int) bool {
	if depth > maxTextSearchDepth {
		return false
	}
	depth++
	switch value.Kind() {
	case reflect.String:
		return !utf8.ValidString(value.String())
	case reflect.Interface, reflect.Pointer:
		return holdsInvalidUTF8(value.Elem(), depth)
	case reflect.Slice, reflect.Array:
		if value.Type().Elem().Kind() == reflect.Uint8 {
			return false
		}
		for i := range value.Len() {
			if holdsInvalidUTF8(value.Index(i), depth) {
				return true
			}
		}
	case reflect.Map:
		for entries := value.MapRange(); entries.Next(); {
			if holdsInvalidUTF8(entries.Key(), depth) || holdsInvalidUTF8(entries.Value(), depth) {
				return true
			}
		}
	case reflect.Struct:
		for i := range value.NumField() {
			if holdsInvalidUTF8(value.Field(i), depth) {
				return true
			}
		}
	}
	return false
}

func (t *transport) abandon(id int64, call *pendingCall) (sent bool) {
	t.mu.Lock()
	defer t.mu.Unlock()
	if t.pending[id] != call {
		return false
	}
	delete(t.pending, id)
	if call.sent {
		t.abandoned[id] = struct{}{}
	} else {
		t.wakeNextLocked()
	}
	return call.sent
}

func cancellableOnServer(method string) bool {
	switch {
	case strings.HasPrefix(method, "server."), strings.HasPrefix(method, "browser."), strings.HasPrefix(method, "requests."):
		return false
	case method == "actions.perform", method == "agent.step":
		return false
	}
	return true
}

func (t *transport) cancelOnServer(id int64, method string) {
	if !cancellableOnServer(method) || t.requireCapability("requestCancellation") != nil {
		return
	}
	go func() {
		ctx, cancel := context.WithTimeout(context.Background(), cancelRequestTimeout)
		defer cancel()
		_ = t.dispatch(ctx, "requests.cancel", map[string]any{"requestId": id}, nil)
	}()
}

func (t *transport) wakeNextLocked() {
	if len(t.pending)+len(t.abandoned) >= t.inFlightLimit {
		return
	}
	select {
	case t.slotFreed <- struct{}{}:
	default:
	}
}

func requestedServerWait(method string, params any) time.Duration {
	fields, _ := params.(map[string]any)
	var total time.Duration
	for path, fallback := range serverWaits[method] {
		if wait, set := waitField(fields, path); set {
			total += wait
		} else {
			total += time.Duration(fallback) * time.Millisecond
		}
	}
	return min(total, maxOperationWait)
}

func waitField(fields map[string]any, path string) (time.Duration, bool) {
	parent, name, nested := strings.Cut(path, ".")
	if !nested {
		value, set := fields[path]
		return milliseconds(value), set && value != nil
	}
	switch inner := fields[parent].(type) {
	case ActionOptions:
		return inner.Timeout, name == "timeout_ms" && inner.Timeout > 0
	case map[string]any:
		return waitField(inner, name)
	}
	return 0, false
}

func milliseconds(value any) time.Duration {
	var ms float64
	switch number := value.(type) {
	case int:
		ms = float64(number)
	case int64:
		ms = float64(number)
	case uint64:
		ms = float64(number)
	case float64:
		ms = number
	default:
		return 0
	}
	if ms <= 0 {
		return 0
	}
	return time.Duration(min(ms, float64(maxOperationWait.Milliseconds()))) * time.Millisecond
}
