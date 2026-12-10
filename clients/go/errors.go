package eoka

import (
	"encoding/json"
	"errors"
	"fmt"
	"strings"
	"time"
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
	if class, ok := sdkCodeClasses[c]; ok {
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
	// ClassTransport means the connection to eoka-server failed or the session ended.
	ClassTransport ErrorClass = "Transport"
	// ClassDeadlineExceeded means a context or SDK default deadline ended the call.
	ClassDeadlineExceeded ErrorClass = "DeadlineExceeded"
)

// Codes the SDK raises itself, without a server reply.
const (
	// CodeOperationRunning means an action was still running when its deadline
	// ended; recover it with Browser.WaitOperation.
	CodeOperationRunning Code = "operation_running"
	// CodeSessionClosed means the session ended: after Close, or because
	// eoka-server exited or broke the connection. It is reported in
	// ClassTransport, and such errors also match ErrClosed.
	CodeSessionClosed Code = "session_closed"
	// CodeDeadlineExceeded means a deadline ended the call, reported in
	// ClassDeadlineExceeded; the error also matches context.DeadlineExceeded.
	CodeDeadlineExceeded Code = "deadline_exceeded"
	// CodeCapabilityUnavailable means the server does not offer a capability
	// the call needs, reported in ClassCapabilityUnavailable.
	CodeCapabilityUnavailable Code = "capability_unavailable"
)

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

	cause  error
	server bool
}

func answeredByServer(err error) bool {
	for err != nil {
		if failure, ok := err.(*Error); ok && failure.server {
			return true
		}
		err = errors.Unwrap(err)
	}
	return false
}

// Unwrap returns the underlying error, such as the decoding failure or the
// failed cleanup step, when the SDK raised the error around one.
func (e *Error) Unwrap() error { return e.cause }

func sdkError(class ErrorClass, code Code, cause error, format string, args ...any) *Error {
	message := fmt.Sprintf(format, args...)
	if cause != nil {
		message += ": " + strings.TrimPrefix(cause.Error(), "eoka: ")
	}
	return &Error{Class: class, Message: message, Detail: &ErrorDetail{Code: code, Message: message}, cause: cause}
}

// Error formats the error with its precise code when it has one, else its class.
func (e *Error) Error() string {
	name := string(e.Class)
	if code := e.Code(); code != "" {
		name = string(code)
	}
	message := "eoka: " + name + ": " + e.Message
	if step := e.nextStep(); step != "" {
		message = strings.TrimRight(message, " .") + ". " + step
	}
	return message
}

func (e *Error) nextStep() string {
	switch {
	case e.Class == ClassDialogOpen || e.Code() == CodeDialogOpen:
		if blocker := e.Blocker(); blocker != nil && blocker.DialogType == "prompt" {
			return "Answer it with ops.New(page).DialogAccept(ctx, ops.DialogAcceptInput{PromptText: ...}) or cancel it with DialogDismiss."
		}
		return "Close it with ops.New(page).DialogAccept or DialogDismiss."
	case e.Class == ClassNavigationPending || e.Code() == CodeNavigationPending:
		return "Keep waiting (Page.WaitUntil with ExpectURL), or abandon the load with Page.Goto."
	case e.Class == ClassPageUnresponsive || e.Code() == CodePageUnresponsive:
		return "Give the page time to settle; if it stays frozen, continue in Browser.NewPage."
	}
	return ""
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

// PageBlocker says what kept a page from answering: an open JavaScript dialog
// (Kind "dialog") or a navigation that has not committed (Kind "navigation").
type PageBlocker struct {
	// Kind is "dialog" or "navigation".
	Kind string
	// DialogType is alert, confirm, prompt or beforeunload, for a dialog.
	DialogType string
	// Message is the dialog's text.
	Message string
	// URL is the pending navigation's address.
	URL string
	// Elapsed is how long the page has been blocked.
	Elapsed time.Duration
}

// Blocker returns the dialog or navigation that blocked the page, for errors
// with class DialogOpen or NavigationPending, or nil.
func (e *Error) Blocker() *PageBlocker {
	var fields struct {
		Blocker *struct {
			Kind       string  `json:"kind"`
			DialogType string  `json:"dialogType"`
			Message    string  `json:"message"`
			URL        *string `json:"url"`
			ElapsedMs  int64   `json:"elapsedMs"`
		} `json:"blocker"`
	}
	if len(e.Data) == 0 || json.Unmarshal(e.Data, &fields) != nil || fields.Blocker == nil || fields.Blocker.Kind == "" {
		return nil
	}
	blocker := fields.Blocker
	result := &PageBlocker{Kind: blocker.Kind, DialogType: blocker.DialogType, Message: blocker.Message, Elapsed: time.Duration(blocker.ElapsedMs) * time.Millisecond}
	if blocker.URL != nil {
		result.URL = *blocker.URL
	}
	return result
}

// NotSent reports whether err proves the request never left the SDK, so the
// server did nothing and the call is safe to repeat. False means it may have
// been sent; for actions, OperationError.Uncertain says more.
func NotSent(err error) bool {
	var unsent *notSent
	if errors.As(err, &unsent) {
		return true
	}
	var config *Error
	return errors.As(err, &config) && config.Code() == CodeInvalidParams && len(config.Data) == 0
}

func serverError(class ErrorClass, message string, data json.RawMessage) *Error {
	failure := &Error{Class: class, Message: message, Data: data, server: true}
	var fields struct {
		Detail *ErrorDetail `json:"detail"`
	}
	if len(data) > 0 && json.Unmarshal(data, &fields) == nil && fields.Detail != nil && fields.Detail.Code != "" {
		failure.Detail = fields.Detail
	}
	return failure
}

var sdkCodeClasses = map[Code]ErrorClass{
	CodeSessionClosed:         ClassTransport,
	CodeDeadlineExceeded:      ClassDeadlineExceeded,
	CodeCapabilityUnavailable: ClassCapabilityUnavailable,
	CodeOperationRunning:      ClassOperation,
}

func launchError(cause error, format string, args ...any) *Error {
	return sdkError(CodeLaunchFailed.Class(), CodeLaunchFailed, cause, format, args...)
}

func codedError(code Code, message string) *Error {
	return &Error{Class: code.Class(), Message: message, Detail: &ErrorDetail{Code: code, Message: message}}
}

func invalidArgument(format string, args ...any) error {
	return codedError(CodeInvalidParams, fmt.Sprintf(format, args...))
}
