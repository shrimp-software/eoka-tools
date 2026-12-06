package eoka

import (
	"context"
	"encoding/json"
)

type AgentObserveOptions struct {
	Cursor      string `json:"cursor,omitempty"`
	Role        string `json:"role,omitempty"`
	Name        string `json:"name,omitempty"`
	MaxControls int    `json:"max_controls,omitempty"`
	TimeoutMS   uint64 `json:"timeout_ms,omitempty"`
}

type AgentStepRequest struct {
	Destination     string         `json:"destination,omitempty"`
	OperationID     string         `json:"operation_id,omitempty"`
	Action          map[string]any `json:"action"`
	Mode            string         `json:"mode,omitempty"`
	Expect          map[string]any `json:"expect,omitempty"`
	TimeoutMS       uint64         `json:"timeout_ms,omitempty"`
	ActionTimeoutMS uint64         `json:"action_timeout_ms,omitempty"`
	MaxControls     int            `json:"max_controls,omitempty"`
}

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

type AgentStepResult struct {
	Status           string            `json:"status"`
	OperationID      string            `json:"operation_id"`
	Operation        *OperationRecord  `json:"operation"`
	OperationError   *ErrorDetail      `json:"operation_error"`
	Observation      *AgentObservation `json:"observation"`
	ObservationError *string           `json:"observation_error"`
}

func (p *Page) AgentObserve(ctx context.Context, options AgentObserveOptions) (AgentObservation, error) {
	var result AgentObservation
	params, err := structParams(options)
	if err != nil {
		return result, err
	}
	err = p.call(ctx, "agent.observe", params, &result)
	return result, err
}

func (p *Page) AgentStep(ctx context.Context, request AgentStepRequest) (AgentStepResult, error) {
	var result AgentStepResult
	if request.OperationID == "" {
		id, err := NewOperationID()
		if err != nil {
			return result, err
		}
		request.OperationID = id
	}
	result.OperationID = request.OperationID
	if err := p.admitOperation(ctx, request.OperationID); err != nil {
		return result, err
	}
	params, err := structParams(request)
	if err != nil {
		return result, err
	}
	if err := p.call(ctx, "agent.step", params, &result); err != nil {
		return result, operationError(request.OperationID, OperationRecord{}, err)
	}
	if result.OperationID != request.OperationID {
		return result, &OperationError{OperationID: request.OperationID, Uncertain: true, Err: &Error{Code: ErrCodeProtocol, Message: "server returned a different operation ID; recover explicitly"}}
	}
	if result.Operation != nil {
		if err := validateOperationRecord(*result.Operation, request.OperationID, p.id); err != nil {
			return result, err
		}
	}
	return result, nil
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
