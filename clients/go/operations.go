package eoka

import (
	"context"
	"crypto/rand"
	"encoding/json"
	"errors"
	"fmt"
	"strings"
	"time"
)

const (
	defaultActionTimeout   = 30 * time.Second
	serverGrace            = 10 * time.Second
	abandonedCancelTimeout = 2 * time.Second
	maxOperationWait       = 24 * time.Hour
)

var actionsRequiringExpectation = map[string]bool{
	"click": true, "type": true, "press_key": true, "submit": true, "drag": true, "insert_text": true,
}

// ActionOptions sets several action options at once. It is an ActionOption;
// zero fields keep their defaults.
type ActionOptions struct {
	// Destination is where the expectation may be satisfied; empty means DestinationCurrent.
	Destination Destination
	// Timeout bounds the action; zero means 30s. A ctx that ends sooner
	// shortens it. A negative Timeout fails with CodeInvalidParams.
	Timeout time.Duration
	// MissingTarget is how long a target that matches nothing may stay missing
	// before the action fails; zero keeps the server default of 5s. A negative
	// MissingTarget fails with CodeInvalidParams.
	MissingTarget time.Duration
	// Expect is the condition that proves the action worked.
	Expect *Expectation
	// WaitForTarget false fails at once when the target is missing.
	WaitForTarget *bool
}

// MarshalJSON encodes the options in the wire form, durations in milliseconds.
func (o ActionOptions) MarshalJSON() ([]byte, error) {
	return json.Marshal(struct {
		Destination     Destination  `json:"destination,omitempty"`
		TimeoutMS       uint64       `json:"timeout_ms,omitempty"`
		MissingTargetMS uint64       `json:"missing_target_ms,omitempty"`
		Expect          *Expectation `json:"expect,omitempty"`
		WaitForTarget   *bool        `json:"wait_for_target,omitempty"`
	}{o.Destination, durationMS(o.Timeout), durationMS(o.MissingTarget), o.Expect, o.WaitForTarget})
}

func durationMS(d time.Duration) uint64 {
	if d <= 0 {
		return 0
	}
	return uint64(max(time.Millisecond, d).Milliseconds())
}

// ErrorDetail is the precise reason for a failure, with recovery advice.
type ErrorDetail struct {
	// Code is the precise reason.
	Code Code `json:"code"`
	// Message explains the reason.
	Message string `json:"message"`
	// Retryable reports whether repeating the call may succeed.
	Retryable *bool `json:"retryable"`
	// Hint is the protocol's recovery advice.
	Hint *string `json:"hint"`
	// Context is extra data about the failure, as sent.
	Context json.RawMessage `json:"context"`
}

// OperationRecord is the server's durable record of one action, kept so a caller
// can learn what happened after a lost reply.
type OperationRecord struct {
	// Error explains a failed operation.
	Error *ErrorDetail `json:"error"`
	// ID identifies the operation.
	ID string `json:"id"`
	// RuntimeID identifies the server run that owns the operation.
	RuntimeID string `json:"runtime_id"`
	// TargetID is the tab the action ran in.
	TargetID string `json:"target_id"`
	// State is where the operation is in its life.
	State OperationState `json:"state"`
	// Outcome says whether completion was proven.
	Outcome Outcome `json:"outcome"`
	// DispatchIntent reports whether input was about to be sent.
	DispatchIntent bool `json:"dispatch_intent"`
	// PreparationIntent reports whether preparation (scrolling, focusing) may have run.
	PreparationIntent bool `json:"preparation_intent"`
	// Receipt is the action's receipt, once finished.
	Receipt *Receipt `json:"receipt"`
	// ErrorCode is the failure's code, when it failed.
	ErrorCode Code `json:"error_code"`
	// Action is the action's kind.
	Action string `json:"action"`
	// StartedAtMS is when the operation started, in Unix milliseconds.
	StartedAtMS uint64 `json:"started_at_ms"`
	// FinishedAtMS is when it finished, in Unix milliseconds.
	FinishedAtMS *uint64 `json:"finished_at_ms"`
}

// StartedAt is when the action started.
func (r OperationRecord) StartedAt() time.Time { return time.UnixMilli(int64(r.StartedAtMS)) }

// FinishedAt is when the action ended, if it has.
func (r OperationRecord) FinishedAt() (time.Time, bool) {
	if r.FinishedAtMS == nil {
		return time.Time{}, false
	}
	return time.UnixMilli(int64(*r.FinishedAtMS)), true
}

// OperationError wraps an action failure with its operation ID and record.
// Uncertain is true when input may have reached the page: recover with
// Browser.WaitOperation before retrying. It is conservative: it is also true
// when the server could not prove the input was never sent, so a true value
// does not mean the action ran.
type OperationError struct {
	// OperationID identifies the operation, for Browser.Operation and WaitOperation.
	OperationID string
	// Uncertain is true when input may have landed and the outcome is unknown; recover the record before retrying.
	Uncertain bool
	// Record is the operation's last known record.
	Record OperationRecord
	// Err is the underlying error.
	Err error
	// Receipt is the action's receipt, when there is one.
	Receipt *Receipt
}

// Error names the operation, says when its outcome is unknown, and gives the cause.
func (e *OperationError) Error() string {
	cause := strings.TrimPrefix(fmt.Sprint(e.Err), "eoka: ")
	if e.Uncertain {
		return fmt.Sprintf("eoka: operation %s: outcome unknown: %s", e.OperationID, cause)
	}
	return fmt.Sprintf("eoka: operation %s: %s", e.OperationID, cause)
}

// Unwrap returns the cause, so errors.Is matches its Code and ErrorClass.
func (e *OperationError) Unwrap() error {
	return e.Err
}

type deadlineError struct {
	what  string
	limit time.Duration
}

func (e *deadlineError) Error() string {
	return fmt.Sprintf("eoka: %s exceeded its %s deadline", e.what, e.limit)
}

func (e *deadlineError) Unwrap() error {
	return context.DeadlineExceeded
}

type contextFailure struct {
	err error
}

func (e *contextFailure) Error() string { return e.coded().Error() }

func (e *contextFailure) coded() *Error {
	if errors.Is(e.err, context.DeadlineExceeded) {
		return sdkError(ClassDeadlineExceeded, CodeDeadlineExceeded, e.err, "the context deadline passed")
	}
	return sdkError(ClassCancelled, CodeCancelled, e.err, "the context was cancelled")
}

// As lets errors.As find the context failure as an *Error with its class and code.
func (e *contextFailure) As(target any) bool {
	if failure, ok := target.(**Error); ok {
		*failure = e.coded()
		return true
	}
	return false
}

func (e *contextFailure) Unwrap() error { return e.err }

func (e *contextFailure) Is(target error) bool {
	if errors.Is(e.err, context.DeadlineExceeded) {
		return target == ClassDeadlineExceeded || target == CodeDeadlineExceeded
	}
	return target == ClassCancelled || target == CodeCancelled
}

func contextError(ctx context.Context) error {
	if cause := context.Cause(ctx); cause != nil {
		return &contextFailure{cause}
	}
	return &contextFailure{ctx.Err()}
}

func operationError(id string, record OperationRecord, err error) error {
	var serverError *Error
	var unsent *notSent
	var lost *transportFailure
	errors.As(err, &serverError)
	uncertain := (!answeredByServer(err) || errors.As(err, &lost)) && !errors.As(err, &unsent)
	operationErr := &OperationError{OperationID: id, Record: record, Receipt: record.Receipt, Uncertain: uncertain, Err: err}
	if serverError != nil {
		var data struct {
			Receipt *Receipt `json:"receipt"`
			Detail  struct {
				Code Code `json:"code"`
			} `json:"detail"`
		}
		if json.Unmarshal(serverError.Data, &data) == nil {
			if data.Receipt != nil {
				operationErr.Receipt = data.Receipt
			}
			operationErr.Uncertain = operationErr.Uncertain || (data.Receipt != nil && data.Receipt.Outcome == OutcomeUnknown) || data.Detail.Code == CodeOutcomeUnknown
		}
	}
	return operationErr
}

func verifiedCompletion(id string, record OperationRecord) (Receipt, error) {
	if record.State == OperationFinishedState && record.Outcome == OutcomeVerifiedComplete && record.Receipt != nil && record.Receipt.Outcome == OutcomeVerifiedComplete && record.ErrorCode == "" {
		return *record.Receipt, nil
	}
	code := record.ErrorCode
	switch {
	case code != "":
	case record.State == OperationRunningState:
		code = CodeOperationRunning
	default:
		code = Code(record.Outcome)
	}
	failure := codedError(code, fmt.Sprintf("operation is %s with outcome %s; verified completion was not established", record.State, record.Outcome))
	if record.Error != nil {
		failure.Message = record.Error.Message
		failure.Detail = record.Error
		failure.Data, _ = json.Marshal(map[string]any{"detail": record.Error})
	}
	return Receipt{}, &OperationError{OperationID: id, Record: record, Receipt: record.Receipt, Uncertain: record.Outcome != OutcomeNotDispatched, Err: failure}
}

// NewOperationID returns a random operation ID for WithOperationID.
func NewOperationID() string {
	var id [16]byte
	_, _ = rand.Read(id[:])
	id[6] = (id[6] & 0x0f) | 0x40
	id[8] = (id[8] & 0x3f) | 0x80
	return fmt.Sprintf("%x-%x-%x-%x-%x", id[:4], id[4:6], id[6:8], id[8:10], id[10:])
}

// Perform starts action and returns its record without waiting for completion
// proof. Most callers want Do. Cancelling ctx while it is in flight also asks
// the server to cancel the operation.
func (p *Page) Perform(ctx context.Context, action Action, options ...ActionOption) (OperationRecord, error) {
	config := configure(options)
	if config.operationID == "" {
		config.operationID = NewOperationID()
	}
	record, err := p.perform(ctx, action, config)
	p.cancelIfAbandoned(ctx, config.operationID, err)
	return record, err
}

func (p *Page) perform(ctx context.Context, action Action, config actionConfig) (OperationRecord, error) {
	var sent AgentAction = action
	if expecting, ok := action.(expectingAction); ok {
		sent = expecting.action
		if config.options.Expect != nil {
			config.refuse(sent.Kind() + " takes its expectation as an argument (or Expecting); the Expect option does not apply")
		}
		config.options.Expect = expecting.expect
	}
	if action != nil {
		sent = config.shape(sent)
	}
	var record OperationRecord
	id := config.operationID
	if id == "" {
		id = NewOperationID()
	}
	if err := p.admitOperation(ctx, id); err != nil {
		return record, err
	}
	if action == nil {
		return record, &OperationError{OperationID: id, Err: &notSent{invalidArgument("Perform needs an action")}}
	}
	if config.misuse != "" {
		return record, &OperationError{OperationID: id, Err: &notSent{invalidArgument("%s", config.misuse)}}
	}
	if actionsRequiringExpectation[sent.Kind()] && config.options.Expect.Kind() == "" {
		return record, &OperationError{OperationID: id, Err: &notSent{codedError(CodeExpectationRequired, sent.Kind()+" requires an expectation before dispatch")}}
	}
	err := p.call(ctx, "actions.perform", map[string]any{"operation_id": id, "action": sent, "options": config.options}, &record)
	if err != nil {
		return record, operationError(id, record, err)
	}
	return record, nil
}

// Operation returns the current record of an operation.
func (b *Browser) Operation(ctx context.Context, id string) (OperationRecord, error) {
	return b.operationCall(ctx, "durableActions", "operations.get", map[string]any{"id": id})
}

// WaitOperation waits until an operation is no longer running, for its
// Timeout (default 30s), ending sooner when ctx's deadline comes first.
func (b *Browser) WaitOperation(ctx context.Context, id string, options ...WaitOption) (OperationRecord, error) {
	budget, err := waitBudget(ctx, options, defaultWaitTimeout, maxOperationWait)
	if err != nil {
		return OperationRecord{}, err
	}
	params := map[string]any{"id": id, "timeout_ms": durationMS(budget)}
	return b.operationCall(ctx, "durableActions", "operations.wait", params)
}

// CancelOperation asks the server to stop a running operation.
func (b *Browser) CancelOperation(ctx context.Context, id string) (OperationRecord, error) {
	return b.operationCall(ctx, "operationCancellation", "operations.cancel", map[string]any{"id": id})
}

func (b *Browser) operationCall(ctx context.Context, capability, method string, params map[string]any) (OperationRecord, error) {
	var record OperationRecord
	if err := b.t.requireCapability(capability); err != nil {
		return record, err
	}
	err := b.t.call(ctx, method, params, &record)
	return record, err
}

func (p *Page) admitOperation(ctx context.Context, id string) error {
	if err := p.b.t.requireCapability("durableActions"); err != nil {
		return operationError(id, OperationRecord{}, err)
	}
	if ctx.Err() != nil {
		return &OperationError{OperationID: id, Err: &notSent{contextError(ctx)}}
	}
	return nil
}

type actionBudget struct {
	ctx    context.Context
	cancel context.CancelFunc
	settle time.Duration
}

func newActionBudget(ctx context.Context, options *ActionOptions) actionBudget {
	deadline, bounded := ctx.Deadline()
	requested := options.Timeout
	if bounded {
		remaining := time.Until(deadline)
		grace := min(serverGrace, remaining/2)
		if requested == 0 {
			requested = defaultActionTimeout
		}
		options.Timeout = min(requested, max(time.Millisecond, remaining-grace))
		return actionBudget{ctx: ctx, cancel: func() {}, settle: grace / 2}
	}
	if requested == 0 {
		requested = defaultActionTimeout
		options.Timeout = requested
	}
	limit := requested + serverGrace
	limited, cancel := context.WithTimeoutCause(ctx, limit, &deadlineError{what: "action", limit: limit})
	return actionBudget{ctx: limited, cancel: cancel, settle: serverGrace / 2}
}

func (budget actionBudget) waitMS() uint64 {
	deadline, _ := budget.ctx.Deadline()
	wait := min(maxOperationWait, time.Until(deadline)-budget.settle)
	if wait <= 0 {
		return 0
	}
	return uint64(wait.Milliseconds())
}

// Do runs action and returns its receipt once completion is verified. Failures
// are *OperationError; check Uncertain before retrying.
func (p *Page) Do(ctx context.Context, action Action, options ...ActionOption) (Receipt, error) {
	return p.do(ctx, action, configure(options))
}

func (p *Page) do(ctx context.Context, action Action, config actionConfig) (Receipt, error) {
	if config.operationID == "" {
		config.operationID = NewOperationID()
	}
	id := config.operationID
	budget := newActionBudget(ctx, &config.options)
	defer budget.cancel()
	receipt, err := p.run(budget, action, config)
	p.cancelIfAbandoned(ctx, id, err)
	return receipt, err
}

func (p *Page) cancelIfAbandoned(ctx context.Context, id string, err error) {
	if err == nil || !errors.Is(ctx.Err(), context.Canceled) || NotSent(err) {
		return
	}
	var operationErr *OperationError
	if !errors.As(err, &operationErr) || operationErr.Uncertain {
		p.cancelAbandoned(ctx, id)
	}
}

func (p *Page) cancelAbandoned(ctx context.Context, id string) {
	cancelCtx, cancel := context.WithTimeout(context.WithoutCancel(ctx), abandonedCancelTimeout)
	defer cancel()
	_, _ = p.b.CancelOperation(cancelCtx, id)
}

func (p *Page) run(budget actionBudget, action Action, config actionConfig) (Receipt, error) {
	id := config.operationID
	record, err := p.perform(budget.ctx, action, config)
	if err != nil {
		return Receipt{}, err
	}
	for waited := false; record.State == OperationRunningState && (!waited || budget.waitMS() > 0); waited = true {
		next, waitErr := p.b.operationCall(budget.ctx, "durableActions", "operations.wait", map[string]any{"id": id, "timeout_ms": budget.waitMS()})
		if waitErr != nil {
			if budget.ctx.Err() != nil {
				waitErr = contextError(budget.ctx)
			}
			return Receipt{}, &OperationError{OperationID: id, Record: record, Receipt: record.Receipt, Uncertain: true, Err: waitErr}
		}
		record = next
	}
	return verifiedCompletion(id, record)
}

// OperationListOptions pages Browser.Operations.
type OperationListOptions struct {
	// Limit caps how many records come back; zero uses the server's default.
	Limit int
	// Before lists only operations started before this time; zero lists from
	// the newest.
	Before time.Time
}

// Operations lists the operations the server remembers, newest first.
func (b *Browser) Operations(ctx context.Context, options OperationListOptions) ([]OperationRecord, error) {
	if options.Limit < 0 {
		return nil, invalidArgument("OperationListOptions.Limit must not be negative, got %d", options.Limit)
	}
	if err := b.t.requireCapability("durableActions"); err != nil {
		return nil, err
	}
	params := map[string]any{}
	if options.Limit > 0 {
		params["limit"] = options.Limit
	}
	if !options.Before.IsZero() {
		params["before_ms"] = options.Before.UnixMilli()
	}
	var records []OperationRecord
	err := b.t.call(ctx, "operations.list", params, &records)
	return records, err
}
