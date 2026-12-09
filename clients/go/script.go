package eoka

import (
	"cmp"
	"context"
	"fmt"
	"strconv"
	"strings"
	"time"
)

// CodeScriptStepFailed is the code of a ScriptRunError: a script step failed.
// The error also matches the failed step's own code.
const CodeScriptStepFailed Code = "script_step_failed"

const defaultScriptRunTimeout = 5 * time.Minute

// ScriptSaveOptions configures SaveScript.
type ScriptSaveOptions struct {
	// Name is the script's name (default "Recorded flow").
	Name string `json:"name,omitempty"`
	// FromStep is the first recorded step to save, numbered as ShowScript lists them (default 1).
	FromStep int `json:"from_step,omitempty"`
	// InlineValues writes typed text literally, passwords included, instead of params.
	InlineValues bool `json:"inline_values,omitempty"`
	// AllowUnstable saves steps whose target has no replayable locator.
	AllowUnstable bool `json:"allow_unstable,omitempty"`
}

// ScriptSaveResult is a YAML script built from this page's recorded actions.
type ScriptSaveResult struct {
	// YAML is the eoka-runner script.
	YAML string `json:"yaml"`
	// Name is the script's name.
	Name string `json:"name"`
	// URL is the page the script starts on.
	URL string `json:"url"`
	// Steps counts the saved steps.
	Steps int `json:"steps"`
	// Params are the params the script needs.
	Params []string `json:"params"`
	// Warnings note steps that may not replay.
	Warnings []string `json:"warnings"`
}

// ScriptRunOptions supplies parameter values and a budget to RunScript.
type ScriptRunOptions struct {
	// Params are values for the script's params, by name.
	Params map[string]string
	// Timeout bounds the run (default 5m). A sooner ctx deadline shortens it;
	// a negative Timeout fails with CodeInvalidParams before sending.
	Timeout time.Duration
}

// ScriptStepSummary describes one script step, without its input values.
type ScriptStepSummary struct {
	// Index is the step's position in the script.
	Index int `json:"index"`
	// Action is the step's action kind.
	Action string `json:"action"`
	// Locator is the step's target, as a one-line locator.
	Locator *string `json:"locator"`
	// URL is the step's navigation address.
	URL *string `json:"url"`
	// Detail adds what else the step does.
	Detail *string `json:"detail"`
	// Frame names the frame the step targets.
	Frame *string `json:"frame"`
}

// ScriptFailedStep is the step that stopped a script run, and why.
type ScriptFailedStep struct {
	ScriptStepSummary
	// OperationID identifies the failed step's operation.
	OperationID *string `json:"operation_id"`
	// Status says how the step failed.
	Status string `json:"status"`
	// Error explains the failure.
	Error *ErrorDetail `json:"error"`
}

// ScriptRunResult reports a script run step by step.
type ScriptRunResult struct {
	// Status says how the run ended.
	Status string `json:"status"`
	// Name is the script's name.
	Name string `json:"name"`
	// Total counts the script's steps.
	Total int `json:"total"`
	// Completed counts the steps that verified.
	Completed int `json:"completed"`
	// Steps summarize the steps that ran.
	Steps []ScriptStepSummary `json:"steps"`
	// FailedStep is the step that stopped the run.
	FailedStep *ScriptFailedStep `json:"failed_step"`
	// Remaining are the steps not run.
	Remaining []ScriptStepSummary `json:"remaining"`
	// Observation is the page after the run stopped.
	Observation *AgentObservation `json:"observation"`
	// ObservationError explains why the page could not be observed.
	ObservationError *string `json:"observation_error"`
	// Next suggests how to continue.
	Next *string `json:"next"`
	// Retargeted lists steps whose recorded target matched nothing and that ran on a fallback target; update the script.
	Retargeted []ScriptRetarget `json:"retargeted"`
}

// ScriptRetarget is a step that ran on one of its recorded fallback targets because the page changed.
type ScriptRetarget struct {
	// Step is the step number, counting the starting navigation as 1.
	Step int `json:"step"`
	// Recorded is the recorded target, which matched nothing.
	Recorded string `json:"recorded"`
	// Used is the fallback target the step ran on.
	Used string `json:"used"`
}

// ScriptTraceStep is one recorded action in the page's trace.
type ScriptTraceStep struct {
	// Index is the step's number, as SaveScript's FromStep counts.
	Index int `json:"index"`
	// Command is the protocol method that ran.
	Command string `json:"command"`
	// Step is the step as it will be saved.
	Step string `json:"step"`
	// PageURL is the page address when the step ran.
	PageURL *string `json:"page_url"`
	// URL is the step's navigation address.
	URL string `json:"url"`
	// Action is the action as sent.
	Action map[string]any `json:"action"`
	// Options are the action options as sent.
	Options map[string]any `json:"options"`
	// Frame is the frame the step targeted.
	Frame *ScriptFrame `json:"frame"`
	// Unstable explains why the target has no replayable locator.
	Unstable *string `json:"unstable"`
}

// ScriptFrame identifies the frame a traced step ran in.
type ScriptFrame struct {
	// URL is the frame's address when recorded.
	URL *string `json:"url"`
	// Name is the frame's name.
	Name *string `json:"name"`
	// Index is the frame's position among its siblings.
	Index *int `json:"index"`
}

// ScriptTrace is the page's recorded actions; Dropped counts steps that fell off the end.
type ScriptTrace struct {
	// Steps are the recorded steps, oldest first.
	Steps []ScriptTraceStep `json:"steps"`
	// Dropped counts steps left out of the trace.
	Dropped int `json:"dropped"`
}

// ScriptRunError is returned when a script run does not complete. It matches
// ClassOperation, CodeScriptStepFailed, and the failed step's own code and
// class with errors.Is.
type ScriptRunError struct {
	// Result is the run's result: the failed step, the steps left and the page as it stands.
	Result ScriptRunResult
}

// Code returns the failed step's code, or CodeScriptStepFailed.
func (e *ScriptRunError) Code() Code {
	if step := e.Result.FailedStep; step != nil && step.Error != nil && step.Error.Code != "" {
		return step.Error.Code
	}
	return CodeScriptStepFailed
}

// Is matches ClassOperation, CodeScriptStepFailed, and the failed step's own
// code and class.
func (e *ScriptRunError) Is(target error) bool {
	switch target := target.(type) {
	case Code:
		return target == CodeScriptStepFailed || e.Code() == target
	case ErrorClass:
		return target == ClassOperation || target == e.Code().Class()
	}
	return false
}

// OperationID returns the failed step's operation ID, if it had one.
func (e *ScriptRunError) OperationID() string {
	if step := e.Result.FailedStep; step != nil && step.OperationID != nil {
		return *step.OperationID
	}
	return ""
}

// Error names the script, the failed step and its cause.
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

// SaveScript turns the page's recorded actions into a replayable YAML script.
func (p *Page) SaveScript(ctx context.Context, options ScriptSaveOptions) (ScriptSaveResult, error) {
	var result ScriptSaveResult
	params, err := structParams(options)
	if err != nil {
		return result, err
	}
	err = p.call(ctx, opScriptSave, params, &result)
	return result, err
}

// RunScript runs a YAML script on this page for options.Timeout (default 5m),
// ending sooner when ctx's deadline comes first. A failed step returns
// *ScriptRunError along with the partial result.
func (p *Page) RunScript(ctx context.Context, yaml string, options ScriptRunOptions) (ScriptRunResult, error) {
	var result ScriptRunResult
	if options.Timeout < 0 {
		return result, invalidArgument("ScriptRunOptions.Timeout must not be negative, got %s", options.Timeout)
	}
	budget := cmp.Or(options.Timeout, defaultScriptRunTimeout)
	if budget > maxOperationWait {
		return result, invalidArgument("ScriptRunOptions.Timeout must be at most %s, got %s", maxOperationWait, budget)
	}
	params := map[string]any{"yaml": yaml, "timeout_ms": serverWait(ctx, budget).Milliseconds()}
	if len(options.Params) > 0 {
		params["params"] = options.Params
	}
	if err := p.call(ctx, opScriptRun, params, &result); err != nil {
		return result, err
	}
	if result.Status != "verified_complete" {
		return result, &ScriptRunError{Result: result}
	}
	return result, nil
}

// ShowScript returns the page's recorded actions.
func (p *Page) ShowScript(ctx context.Context) (ScriptTrace, error) {
	var result ScriptTrace
	err := p.call(ctx, opScriptShow, nil, &result)
	return result, err
}

// ClearScript clears the page's recorded actions and returns how many it dropped.
func (p *Page) ClearScript(ctx context.Context) (int, error) {
	var result struct {
		Cleared int `json:"cleared"`
	}
	err := p.call(ctx, opScriptClear, nil, &result)
	return result.Cleared, err
}
