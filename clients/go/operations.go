package eoka

import (
	"context"
	"crypto/rand"
	"encoding/json"
	"errors"
	"fmt"
	"time"
)

const (
	defaultActionTimeout = 30 * time.Second
	serverGrace          = 10 * time.Second
	maxOperationWait     = 24 * time.Hour
)

var actionsRequiringExpectation = map[string]bool{
	"click": true, "type": true, "press_key": true, "submit": true, "drag": true, "insert_text": true,
}

type ActionOptions struct {
	Destination   string         `json:"destination,omitempty"`
	TimeoutMS     uint64         `json:"timeout_ms,omitempty"`
	Expect        map[string]any `json:"expect,omitempty"`
	WaitForTarget *bool          `json:"wait_for_target,omitempty"`
}

type ErrorDetail struct {
	Code      string          `json:"code"`
	Message   string          `json:"message"`
	Retryable *bool           `json:"retryable"`
	Hint      *string         `json:"hint"`
	Context   json.RawMessage `json:"context"`
}

type OperationRecord struct {
	Error             *ErrorDetail    `json:"error"`
	ID                string          `json:"id"`
	RuntimeID         string          `json:"runtime_id"`
	TargetID          string          `json:"target_id"`
	State             string          `json:"state"`
	Outcome           string          `json:"outcome"`
	DispatchIntent    bool            `json:"dispatch_intent"`
	PreparationIntent bool            `json:"preparation_intent"`
	Receipt           json.RawMessage `json:"receipt"`
	ErrorCode         string          `json:"error_code"`
}

type OperationError struct {
	OperationID string
	Uncertain   bool
	Record      OperationRecord
	Err         error
	Receipt     json.RawMessage
}

func (e *OperationError) Error() string {
	if e.Uncertain {
		return fmt.Sprintf("operation %s: outcome unknown: %v", e.OperationID, e.Err)
	}
	return fmt.Sprintf("operation %s: %v", e.OperationID, e.Err)
}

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

func contextError(ctx context.Context) error {
	if cause := context.Cause(ctx); cause != nil {
		return cause
	}
	return ctx.Err()
}

func operationError(id string, record OperationRecord, err error) error {
	var serverError *Error
	operationErr := &OperationError{OperationID: id, Record: record, Receipt: record.Receipt, Uncertain: !errors.As(err, &serverError), Err: err}
	var transportErr *transportFailure
	if errors.As(err, &transportErr) {
		operationErr.Uncertain = true
	}
	if serverError != nil {
		var data struct {
			Receipt json.RawMessage `json:"receipt"`
			Detail  struct {
				Code string `json:"code"`
			} `json:"detail"`
		}
		if json.Unmarshal(serverError.Data, &data) == nil {
			operationErr.Receipt = data.Receipt
			operationErr.Uncertain = operationErr.Uncertain || receiptOutcome(data.Receipt) == "outcome_unknown" || data.Detail.Code == "outcome_unknown"
		}
	}
	return operationErr
}

func localOperationError(id, code, message string) error {
	return &OperationError{OperationID: id, Err: &Error{Code: code, Message: message}}
}

func hasReceipt(receipt json.RawMessage) bool {
	return len(receipt) != 0 && string(receipt) != "null"
}

func receiptOutcome(receipt json.RawMessage) string {
	var fields struct {
		Outcome string `json:"outcome"`
	}
	_ = json.Unmarshal(receipt, &fields)
	return fields.Outcome
}

func validateOperationRecord(record OperationRecord, id, targetID string) error {
	consistent := record.ID == id && (targetID == "" || record.TargetID == targetID)
	if consistent && hasReceipt(record.Receipt) {
		var receipt struct {
			TargetID string `json:"target_id"`
		}
		consistent = json.Unmarshal(record.Receipt, &receipt) == nil && receipt.TargetID == record.TargetID
	}
	if consistent {
		return nil
	}
	scope := ""
	if targetID != "" {
		scope = " on page " + targetID
	}
	return &OperationError{OperationID: id, Record: record, Receipt: record.Receipt, Uncertain: true, Err: &Error{Code: ErrCodeProtocol, Message: "received an inconsistent operation record for " + id + scope + "; recover the operation explicitly"}}
}

func verifiedCompletion(id, pageID string, record OperationRecord) error {
	if err := validateOperationRecord(record, id, pageID); err != nil {
		return err
	}
	if record.State == "finished" && record.Outcome == "verified_complete" && receiptOutcome(record.Receipt) == "verified_complete" && record.ErrorCode == "" {
		return nil
	}
	code := record.ErrorCode
	switch {
	case code != "":
	case record.State == "running":
		code = ErrCodeOperationRunning
	default:
		code = record.Outcome
	}
	failure := &Error{Code: code, Message: fmt.Sprintf("operation is %s with outcome %s; verified completion was not established", record.State, record.Outcome)}
	if record.Error != nil {
		failure.Message = record.Error.Message
		failure.Data, _ = json.Marshal(record.Error)
	}
	return &OperationError{OperationID: id, Record: record, Receipt: record.Receipt, Uncertain: record.Outcome != "not_dispatched", Err: failure}
}

func NewOperationID() (string, error) {
	var id [16]byte
	if _, err := rand.Read(id[:]); err != nil {
		return "", err
	}
	id[6] = (id[6] & 0x0f) | 0x40
	id[8] = (id[8] & 0x3f) | 0x80
	return fmt.Sprintf("%x-%x-%x-%x-%x", id[:4], id[4:6], id[6:8], id[8:10], id[10:]), nil
}

func (p *Page) Perform(ctx context.Context, id string, action map[string]any, options ActionOptions) (OperationRecord, error) {
	var record OperationRecord
	if id == "" {
		generated, err := NewOperationID()
		if err != nil {
			return record, err
		}
		id = generated
	}
	if err := p.admitOperation(ctx, id); err != nil {
		return record, err
	}
	if kind, _ := action["kind"].(string); actionsRequiringExpectation[kind] && len(options.Expect) == 0 {
		return record, localOperationError(id, ErrCodeExpectationRequired, kind+" requires ActionOptions.Expect before dispatch")
	}
	err := p.call(ctx, "actions.perform", map[string]any{"operation_id": id, "action": action, "options": options}, &record)
	if err != nil {
		return record, operationError(id, record, err)
	}
	if err := validateOperationRecord(record, id, p.id); err != nil {
		return record, err
	}
	return record, nil
}

func (b *Browser) Operation(ctx context.Context, id string) (OperationRecord, error) {
	return b.operationCall(ctx, "durableActions", "operations.get", id, map[string]any{"id": id})
}

func (b *Browser) WaitOperation(ctx context.Context, id string, timeoutMS uint64) (OperationRecord, error) {
	params := map[string]any{"id": id}
	if timeoutMS != 0 {
		params["timeout_ms"] = timeoutMS
	}
	return b.operationCall(ctx, "durableActions", "operations.wait", id, params)
}

func (b *Browser) CancelOperation(ctx context.Context, id string) (OperationRecord, error) {
	return b.operationCall(ctx, "operationCancellation", "operations.cancel", id, map[string]any{"id": id})
}

func (b *Browser) operationCall(ctx context.Context, capability, method, id string, params map[string]any) (OperationRecord, error) {
	var record OperationRecord
	if err := b.t.requireCapability(capability); err != nil {
		return record, err
	}
	if err := b.t.call(ctx, method, params, &record); err != nil {
		return record, err
	}
	return record, validateOperationRecord(record, id, "")
}

func (p *Page) admitOperation(ctx context.Context, id string) error {
	if err := p.b.t.requireCapability("durableActions"); err != nil {
		return operationError(id, OperationRecord{}, err)
	}
	if ctx.Err() != nil {
		return &OperationError{OperationID: id, Err: contextError(ctx)}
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
	requested := time.Duration(options.TimeoutMS) * time.Millisecond
	if bounded {
		if requested != 0 {
			return actionBudget{ctx: ctx, cancel: func() {}}
		}
		remaining := time.Until(deadline)
		grace := min(serverGrace, remaining/2)
		options.TimeoutMS = uint64(max(time.Millisecond, remaining-grace).Milliseconds())
		return actionBudget{ctx: ctx, cancel: func() {}, settle: grace / 2}
	}
	if requested == 0 {
		requested = defaultActionTimeout
		options.TimeoutMS = uint64(requested.Milliseconds())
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

func (p *Page) performAndWait(ctx context.Context, action map[string]any, options []ActionOptions) error {
	id, err := NewOperationID()
	if err != nil {
		return err
	}
	option := ActionOptions{}
	if len(options) > 0 {
		option = options[0]
	}
	budget := newActionBudget(ctx, &option)
	defer budget.cancel()
	record, err := p.Perform(budget.ctx, id, action, option)
	if err != nil {
		return err
	}
	for waited := false; record.State == "running" && (!waited || budget.waitMS() > 0); waited = true {
		next, waitErr := p.b.operationCall(budget.ctx, "durableActions", "operations.wait", id, map[string]any{"id": id, "timeout_ms": budget.waitMS()})
		var inconsistent *OperationError
		if errors.As(waitErr, &inconsistent) {
			return waitErr
		}
		if waitErr != nil {
			if budget.ctx.Err() != nil {
				waitErr = contextError(budget.ctx)
			}
			return &OperationError{OperationID: id, Record: record, Receipt: record.Receipt, Uncertain: true, Err: waitErr}
		}
		record = next
	}
	return verifiedCompletion(id, p.id, record)
}
