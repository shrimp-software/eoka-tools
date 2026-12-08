package eoka

import (
	"encoding/json"
	"errors"
	"fmt"
)

// Code identifies an eoka failure. ErrCode* constants are protocol error classes
// and Code* constants are the precise reasons inside them. A Code is itself an
// error, so errors.Is(err, eoka.CodeDialogOpen) matches through any wrapping.
type Code string

func (c Code) Error() string {
	return "eoka: " + string(c)
}

// Codes the SDK raises itself, without a server reply.
const (
	ErrCodeCapabilityUnavailable Code = "CapabilityUnavailable"
	ErrCodeEvaluation            Code = "Evaluation"
	ErrCodeProtocol              Code = "Protocol"
	ErrCodeOperationRunning      Code = "OperationRunning"
)

// Error is a failure reported by eoka-server or by an argument check in this
// package. It matches both its class and its detail code with errors.Is.
type Error struct {
	// Code is the protocol error class, such as ErrCodeDialogOpen.
	Code    Code
	Message string
	// Detail carries the precise reason, its hint and context, when the server sent one.
	Detail *ErrorDetail
	// Data is the raw error data: detail, receipt, operation ID, blocker or CDP error.
	Data json.RawMessage
}

func (e *Error) Error() string {
	return "eoka: " + string(e.Code) + ": " + e.Message
}

// Is reports whether target is a Code equal to the error's class or its detail code.
func (e *Error) Is(target error) bool {
	code, ok := target.(Code)
	return ok && (e.Code == code || e.Detail != nil && e.Detail.Code == code)
}

// HasCode reports whether err matches code as a class or a detail code.
// It is errors.Is(err, code).
func HasCode(err error, code Code) bool {
	return errors.Is(err, code)
}

func serverError(code Code, message string, data json.RawMessage) *Error {
	failure := &Error{Code: code, Message: message, Data: data}
	var fields struct {
		Detail *ErrorDetail `json:"detail"`
	}
	if len(data) > 0 && json.Unmarshal(data, &fields) == nil && fields.Detail != nil && fields.Detail.Code != "" {
		failure.Detail = fields.Detail
	}
	return failure
}

func invalidArgument(format string, args ...any) error {
	return &Error{Code: ErrCodeInvalidParams, Message: fmt.Sprintf(format, args...)}
}

// Hint returns the recovery advice the protocol gives for a detail code, or
// "" for a class or an unknown code.
func (c Code) Hint() string {
	if hint, ok := codeHints[c]; ok {
		return hint
	}
	return ""
}
