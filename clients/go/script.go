package eoka

import (
	"context"
	"fmt"
	"strconv"
	"strings"
	"time"
)

const ErrCodeScriptStepFailed Code = "script_step_failed"

const defaultScriptRunTimeout = 5 * time.Minute

type ScriptSaveOptions struct {
	Name          string `json:"name,omitempty"`
	FromStep      int    `json:"from_step,omitempty"`
	InlineValues  bool   `json:"inline_values,omitempty"`
	AllowUnstable bool   `json:"allow_unstable,omitempty"`
}

type ScriptSaveResult struct {
	YAML     string   `json:"yaml"`
	Name     string   `json:"name"`
	URL      string   `json:"url"`
	Steps    int      `json:"steps"`
	Params   []string `json:"params"`
	Warnings []string `json:"warnings"`
}

type ScriptRunOptions struct {
	Params  map[string]string
	Timeout time.Duration
}

type ScriptStepSummary struct {
	Index   int     `json:"index"`
	Action  string  `json:"action"`
	Locator *string `json:"locator"`
	URL     *string `json:"url"`
	Detail  *string `json:"detail"`
	Frame   *string `json:"frame"`
}

type ScriptFailedStep struct {
	ScriptStepSummary
	OperationID *string      `json:"operation_id"`
	Status      string       `json:"status"`
	Error       *ErrorDetail `json:"error"`
}

type ScriptRunResult struct {
	Status           string              `json:"status"`
	Name             string              `json:"name"`
	Total            int                 `json:"total"`
	Completed        int                 `json:"completed"`
	Steps            []ScriptStepSummary `json:"steps"`
	FailedStep       *ScriptFailedStep   `json:"failed_step"`
	Remaining        []ScriptStepSummary `json:"remaining"`
	Observation      *AgentObservation   `json:"observation"`
	ObservationError *string             `json:"observation_error"`
	Next             *string             `json:"next"`
}

type ScriptTraceStep struct {
	Index    int            `json:"index"`
	Command  string         `json:"command"`
	Step     string         `json:"step"`
	PageURL  *string        `json:"page_url"`
	URL      string         `json:"url"`
	Action   map[string]any `json:"action"`
	Options  map[string]any `json:"options"`
	Frame    *ScriptFrame   `json:"frame"`
	Unstable *string        `json:"unstable"`
}

type ScriptFrame struct {
	URL   *string `json:"url"`
	Name  *string `json:"name"`
	Index *int    `json:"index"`
}

type ScriptTrace struct {
	Steps   []ScriptTraceStep `json:"steps"`
	Dropped int               `json:"dropped"`
}

type ScriptRunError struct {
	Result ScriptRunResult
}

func (e *ScriptRunError) Code() Code {
	if step := e.Result.FailedStep; step != nil && step.Error != nil && step.Error.Code != "" {
		return step.Error.Code
	}
	return ErrCodeScriptStepFailed
}

func (e *ScriptRunError) Is(target error) bool {
	code, ok := target.(Code)
	return ok && e.Code() == code
}

func (e *ScriptRunError) OperationID() string {
	if step := e.Result.FailedStep; step != nil && step.OperationID != nil {
		return *step.OperationID
	}
	return ""
}

func (e *ScriptRunError) Error() string {
	var message strings.Builder
	fmt.Fprintf(&message, "eoka: %s: script %s stopped", string(e.Code()), strconv.Quote(e.Result.Name))
	reason := "the run ended " + e.Result.Status
	if step := e.Result.FailedStep; step != nil {
		fmt.Fprintf(&message, " at step %d (%s)", step.Index, step.Action)
		if step.Error != nil && step.Error.Message != "" {
			reason = step.Error.Message
		}
	}
	fmt.Fprintf(&message, " after %d of %d steps: %s", e.Result.Completed, e.Result.Total, reason)
	if e.Result.Next != nil {
		message.WriteString(". " + *e.Result.Next)
	}
	return message.String()
}

func (p *Page) SaveScript(ctx context.Context, options ScriptSaveOptions) (ScriptSaveResult, error) {
	var result ScriptSaveResult
	params, err := structParams(options)
	if err != nil {
		return result, err
	}
	err = p.call(ctx, OpScriptSave, params, &result)
	return result, err
}

func (p *Page) RunScript(ctx context.Context, yaml string, options ScriptRunOptions) (ScriptRunResult, error) {
	var result ScriptRunResult
	timeout := options.Timeout
	if timeout == 0 {
		timeout = defaultScriptRunTimeout
	}
	if timeout < time.Millisecond {
		return result, &Error{Code: ErrCodeInvalidParams, Message: "the script run timeout must be at least 1ms"}
	}
	params := map[string]any{"yaml": yaml, "timeout_ms": timeout.Milliseconds()}
	if len(options.Params) > 0 {
		params["params"] = options.Params
	}
	if err := p.call(ctx, OpScriptRun, params, &result); err != nil {
		return result, err
	}
	if result.Status != "verified_complete" {
		return result, &ScriptRunError{Result: result}
	}
	return result, nil
}

func (p *Page) ShowScript(ctx context.Context) (ScriptTrace, error) {
	var result ScriptTrace
	err := p.call(ctx, OpScriptShow, nil, &result)
	return result, err
}

func (p *Page) ClearScript(ctx context.Context) (int, error) {
	var result struct {
		Cleared int `json:"cleared"`
	}
	err := p.call(ctx, OpScriptClear, nil, &result)
	return result.Cleared, err
}
