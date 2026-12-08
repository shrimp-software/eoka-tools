package eoka

import (
	"context"
	"encoding/json"
	"time"
)

const (
	minAgentWait = 50 * time.Millisecond
	maxAgentWait = time.Minute
)

// AgentMode chooses how AgentStep treats its action.
type AgentMode string

const (
	// AgentExplore runs the action without an expectation and reports what it saw.
	AgentExplore AgentMode = "explore"
	// AgentVerify requires the step's expectation, like Page.Do. It is the default.
	AgentVerify AgentMode = "verify"
)

// AgentObserveOptions filters and pages an AgentObserve snapshot.
type AgentObserveOptions struct {
	// Cursor continues from a previous observation's NextCursor.
	Cursor      string `json:"cursor,omitempty"`
	Role        string `json:"role,omitempty"`
	Name        string `json:"name,omitempty"`
	MaxControls int    `json:"max_controls,omitempty"`
}

// AgentStepRequest runs one action and then observes the page, for agent loops.
type AgentStepRequest struct {
	Destination Destination  `json:"destination,omitempty"`
	OperationID string       `json:"operation_id,omitempty"`
	Action      Action       `json:"action"`
	Mode        AgentMode    `json:"mode,omitempty"`
	Expect      *Expectation `json:"expect,omitempty"`
	// ActionTimeout bounds the action within the step; zero ends it when the
	// step's response is due.
	ActionTimeout time.Duration `json:"-"`
	MaxControls   int           `json:"max_controls,omitempty"`
}

// MarshalJSON encodes the request in the wire form, durations in milliseconds.
func (r AgentStepRequest) MarshalJSON() ([]byte, error) {
	type fields AgentStepRequest
	return json.Marshal(struct {
		fields
		ActionTimeoutMS uint64 `json:"action_timeout_ms,omitempty"`
	}{fields(r), durationMS(r.ActionTimeout)})
}

// AgentControl is one interactive control in an observation. Target is a
// one-line locator for ParseLocator.
type AgentControl struct {
	Focused           bool    `json:"focused"`
	Editable          bool    `json:"editable"`
	Readonly          bool    `json:"readonly"`
	Required          bool    `json:"required"`
	Invalid           bool    `json:"invalid"`
	ValidationMessage *string `json:"validation_message"`
	Target            string  `json:"target"`
	Role              string  `json:"role"`
	Name              string  `json:"name"`
	Disabled          bool    `json:"disabled"`
	Checked           *bool   `json:"checked"`
	Expanded          *bool   `json:"expanded"`
	Frame             *string `json:"frame,omitempty"`
}

// AgentObservation is a compact, paged snapshot of a page's controls and tabs.
type AgentObservation struct {
	NextCursor    *string           `json:"next_cursor"`
	TotalControls int               `json:"total_controls"`
	ObservationID string            `json:"observation_id"`
	TabID         string            `json:"tab_id"`
	Page          json.RawMessage   `json:"page"`
	Tabs          []json.RawMessage `json:"tabs"`
	Controls      []AgentControl    `json:"controls"`
	Truncated     bool              `json:"truncated"`
	Warnings      []string          `json:"warnings"`
}

// AgentStepResult is the action's record or error and the observation after it.
type AgentStepResult struct {
	Status           string            `json:"status"`
	OperationID      string            `json:"operation_id"`
	Operation        *OperationRecord  `json:"operation"`
	OperationError   *ErrorDetail      `json:"operation_error"`
	Observation      *AgentObservation `json:"observation"`
	ObservationError *string           `json:"observation_error"`
}

// AgentObserve returns the page's interactive controls, for agents choosing
// the next action. The observation ends just before the ctx deadline (50ms to
// 60s), or after 3s when ctx has none.
func (p *Page) AgentObserve(ctx context.Context, options AgentObserveOptions) (AgentObservation, error) {
	var result AgentObservation
	params, err := structParams(options)
	if err != nil {
		return result, err
	}
	agentWait(ctx, params)
	err = p.call(ctx, "agent.observe", params, &result)
	return result, err
}

// AgentStep performs request.Action and observes the page afterwards in one
// call. The step answers just before the ctx deadline (50ms to 60s), or after
// 10s when ctx has none.
func (p *Page) AgentStep(ctx context.Context, request AgentStepRequest) (AgentStepResult, error) {
	var result AgentStepResult
	if request.OperationID == "" {
		request.OperationID = NewOperationID()
	}
	result.OperationID = request.OperationID
	if err := p.admitOperation(ctx, request.OperationID); err != nil {
		return result, err
	}
	params, err := structParams(request)
	if err != nil {
		return result, err
	}
	agentWait(ctx, params)
	if err := p.call(ctx, "agent.step", params, &result); err != nil {
		return result, operationError(request.OperationID, OperationRecord{}, err)
	}
	return result, nil
}

func agentWait(ctx context.Context, params map[string]any) {
	if _, bounded := ctx.Deadline(); bounded {
		params["timeout_ms"] = max(minAgentWait, serverWait(ctx, 0, maxAgentWait)).Milliseconds()
	}
}

func structParams(value any) (map[string]any, error) {
	data, err := json.Marshal(value)
	if err != nil {
		return nil, err
	}
	var params map[string]any
	err = json.Unmarshal(data, &params)
	return params, err
}
