package eoka

import (
	"encoding/json"
	"fmt"
)

// ErrorClass is the protocol's coarse error class, such as ClassDialogOpen or
// ClassInvalidParams. An ErrorClass is itself an error, so
// errors.Is(err, eoka.ClassTimeout) matches through any wrapping.
type ErrorClass string

// Error makes an ErrorClass usable as an errors.Is target.
func (c ErrorClass) Error() string {
	return "eoka: " + string(c)
}

// Code is the precise reason for a failure, such as CodeDialogOpen
// ("dialog_open"). A Code is itself an error, so errors.Is(err,
// eoka.CodeDialogOpen) matches through any wrapping, including
// *OperationError.
type Code string

// Error makes a Code usable as an errors.Is target.
func (c Code) Error() string {
	return "eoka: " + string(c)
}

// Hint returns the recovery advice the protocol gives for a code, or "" for an
// unknown code.
func (c Code) Hint() string {
	return codeHints[c]
}

// Class returns the protocol error class the server reports this code in, or
// ClassOperation for a code the protocol does not list.
func (c Code) Class() ErrorClass {
	if class, ok := codeClasses[c]; ok {
		return class
	}
	return ClassOperation
}

// Classes the SDK raises itself, without a server reply.
const (
	// ClassCapabilityUnavailable means the server does not offer a capability the call needs.
	ClassCapabilityUnavailable ErrorClass = "CapabilityUnavailable"
	// ClassEvaluation means a page script's result could not be decoded.
	ClassEvaluation ErrorClass = "Evaluation"
	// ClassProtocol means the server's reply broke the protocol.
	ClassProtocol ErrorClass = "Protocol"
)

// CodeOperationRunning means an action was still running when its deadline
// ended; recover it with Browser.WaitOperation.
const CodeOperationRunning Code = "operation_running"

// Error is a failure reported by eoka-server or by an argument check in this
// package. errors.Is matches it against its Class and its Detail.Code.
type Error struct {
	// Class is the protocol error class, such as ClassDialogOpen.
	Class ErrorClass
	// Message is the server's or the SDK's explanation.
	Message string
	// Detail carries the precise reason, its hint and context, when there is one.
	Detail *ErrorDetail
	// Data is the raw error data: detail, receipt, operation ID, blocker or CDP error.
	Data json.RawMessage
}

// Error formats the error with its precise code when it has one, else its class.
func (e *Error) Error() string {
	if code := e.Code(); code != "" {
		return "eoka: " + string(code) + ": " + e.Message
	}
	return "eoka: " + string(e.Class) + ": " + e.Message
}

// Code returns the precise reason, or "" when the error carries none.
func (e *Error) Code() Code {
	if e.Detail == nil {
		return ""
	}
	return e.Detail.Code
}

// Is reports whether target is the error's ErrorClass or its Code.
func (e *Error) Is(target error) bool {
	switch target := target.(type) {
	case ErrorClass:
		return e.Class == target
	case Code:
		return e.Detail != nil && e.Detail.Code == target
	}
	return false
}

func serverError(class ErrorClass, message string, data json.RawMessage) *Error {
	failure := &Error{Class: class, Message: message, Data: data}
	var fields struct {
		Detail *ErrorDetail `json:"detail"`
	}
	if len(data) > 0 && json.Unmarshal(data, &fields) == nil && fields.Detail != nil && fields.Detail.Code != "" {
		failure.Detail = fields.Detail
	}
	return failure
}

func codedError(code Code, message string) *Error {
	return &Error{Class: code.Class(), Message: message, Detail: &ErrorDetail{Code: code, Message: message}}
}

func invalidArgument(format string, args ...any) error {
	return codedError(CodeInvalidParams, fmt.Sprintf(format, args...))
}
