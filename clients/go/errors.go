package eoka

import (
	"encoding/json"
	"errors"
	"fmt"
)

type Code string

func (c Code) Error() string {
	return "eoka: " + string(c)
}

const (
	ErrCodeCapabilityUnavailable Code = "CapabilityUnavailable"
	ErrCodeEvaluation            Code = "Evaluation"
	ErrCodeProtocol              Code = "Protocol"
	ErrCodeOperationRunning      Code = "OperationRunning"
	ErrCodeExpectationRequired        = CodeExpectationRequired
)

type Error struct {
	Code    Code
	Message string
	Data    json.RawMessage
}

func (e *Error) Error() string {
	return fmt.Sprintf("eoka: %s: %s", e.Code, e.Message)
}

func (e *Error) Is(target error) bool {
	code, ok := target.(Code)
	return ok && e.Code == code
}

func HasCode(err error, code Code) bool {
	var e *Error
	if errors.As(err, &e) {
		return e.Code == code
	}
	return false
}

func invalidArgument(format string, args ...any) error {
	return &Error{Code: ErrCodeInvalidParams, Message: fmt.Sprintf(format, args...)}
}
