package eoka

import (
	"context"
	"encoding/json"
	"time"
)

const (
	minAgentWait       = 50 * time.Millisecond
	defaultObserveWait = 3 * time.Second
	defaultStepWait    = 10 * time.Second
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
	Action      AgentAction  `json:"action"`
	Mode        AgentMode    `json:"mode,omitempty"`
	Expect      *Expectation `json:"expect,omitempty"`
	// ActionTimeout bounds the action within the step; zero ends it when the
	// step's response is due.
	ActionTimeout time.Duration `json:"-"`
	MaxControls   int           `json:"max_controls,omitempty"`
}

// MarshalJSON encodes the request in the wire form, durations in milliseconds.
// Action must be one that agent.step accepts: Click (not Human or Double),
// Fill, Type with a Target, Focus, Select with one value, SelectOption, Hover,
// ScrollIntoView, PressKey, Navigate without Referrer or Headers, and History
// -1 or 1. Targets travel in their one-line form, so Exact, Nth and InFrame do
// not apply; anything else fails with CodeInvalidParams before sending.
func (r AgentStepRequest) MarshalJSON() ([]byte, error) {
	if r.ActionTimeout < 0 {
		return nil, invalidArgument("AgentStepRequest.ActionTimeout must not be negative; leave it zero for the server default")
	}
	if expecting, ok := r.Action.(expectingAction); ok {
		if r.Expect != nil {
			return nil, invalidArgument("AgentStepRequest has an expectation in both Action.Expecting and Expect; pass it once")
		}
		r.Action, r.Expect = expecting.action, expecting.expect
	}
	action, err := agentAction(r.Action)
	if err != nil {
		return nil, err
	}
	type fields AgentStepRequest
	return json.Marshal(struct {
		fields
		Action          map[string]any `json:"action"`
		ActionTimeoutMS uint64         `json:"action_timeout_ms,omitempty"`
	}{fields(r), action, durationMS(r.ActionTimeout)})
}

func agentAction(action AgentAction) (map[string]any, error) {
	target := func(kind string, l Locator) (map[string]any, error) {
		if _, err := l.MarshalJSON(); err != nil {
			return nil, err
		}
		if l.hasIndex || l.frameID != "" || l.query.Exact {
			return nil, invalidArgument("agent.step targets are one-line locators, so Exact, Nth and InFrame do not apply to %s; use Page.Do", l)
		}
		return map[string]any{"kind": kind, "target": l.String()}, nil
	}
	withMode := func(fields map[string]any, mode InputMode) {
		if mode != "" {
			fields["input_mode"] = mode
		}
	}
	switch a := action.(type) {
	case Click:
		if a.Human || a.Double {
			return nil, invalidArgument("agent.step clicks once without human movement; use Page.Do for human or double clicks")
		}
		return target("click", a.Target)
	case Fill:
		fields, err := target("fill", a.Target)
		if err == nil {
			fields["value"] = a.Value
			withMode(fields, a.Mode)
		}
		return fields, err
	case Type:
		if a.Target.IsZero() {
			return nil, invalidArgument("agent.step types into a Target; Type without one is not supported here")
		}
		fields, err := target("type", a.Target)
		if err == nil {
			fields["text"] = a.Text
			withMode(fields, a.Mode)
		}
		return fields, err
	case Select:
		if len(a.Values) != 1 {
			return nil, invalidArgument("agent.step selects exactly one value, got %d", len(a.Values))
		}
		fields, err := target("select", a.Target)
		if err == nil {
			fields["value"] = a.Values[0]
		}
		return fields, err
	case SelectOption:
		fields, err := target("select", a.Target)
		if err == nil {
			fields["value"] = a.Value
		}
		return fields, err
	case Focus:
		return target("focus", a.Target)
	case Hover:
		if a.Human {
			return nil, invalidArgument("agent.step hovers without human movement; use Page.Do for a human hover")
		}
		return target("hover", a.Target)
	case ScrollIntoView:
		return target("scroll_into_view", a.Target)
	case PressKey:
		return map[string]any{"kind": "press_key", "key": a.Key}, nil
	case Navigate:
		if a.Referrer != "" || len(a.Headers) != 0 {
			return nil, invalidArgument("agent.step navigates without Referrer or Headers; use Page.Do for those")
		}
		return map[string]any{"kind": "navigate", "url": a.URL}, nil
	case History:
		switch a.Delta {
		case -1:
			return map[string]any{"kind": "back"}, nil
		case 1:
			return map[string]any{"kind": "forward"}, nil
		}
		return nil, invalidArgument("agent.step goes back (-1) or forward (1), not History{%d}", a.Delta)
	case nil:
		return nil, invalidArgument("AgentStepRequest.Action is nil")
	}
	return nil, invalidArgument("agent.step does not accept %s actions; use Page.Do", action.Kind())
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

// AgentFrame is a frame's text summary inside an observation.
type AgentFrame struct {
	URL         string   `json:"url"`
	Title       string   `json:"title"`
	Headings    []string `json:"headings"`
	Messages    []string `json:"messages"`
	TextExcerpt string   `json:"text_excerpt"`
	Truncated   bool     `json:"truncated"`
}

// AgentPage is the observed page's summary: its frame summary plus the tab,
// document.readyState and child frames.
type AgentPage struct {
	AgentFrame
	TabID      string       `json:"tab_id"`
	ReadyState string       `json:"ready_state"`
	Frames     []AgentFrame `json:"frames,omitempty"`
}

// AgentTab is an open tab in an observation; Selected marks the observed one.
type AgentTab struct {
	ID       string `json:"id"`
	Selected bool   `json:"selected"`
	Title    string `json:"title"`
	URL      string `json:"url"`
}

// AgentObservation is a compact, paged snapshot of a page's controls and tabs.
type AgentObservation struct {
	NextCursor    *string        `json:"next_cursor"`
	TotalControls int            `json:"total_controls"`
	ObservationID string         `json:"observation_id"`
	TabID         string         `json:"tab_id"`
	Page          *AgentPage     `json:"page"`
	Tabs          []AgentTab     `json:"tabs"`
	Controls      []AgentControl `json:"controls"`
	Truncated     bool           `json:"truncated"`
	Warnings      []string       `json:"warnings"`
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
// the next action. It waits up to 3s for the page to settle, less when ctx's
// deadline comes sooner (never under 50ms).
func (p *Page) AgentObserve(ctx context.Context, options AgentObserveOptions) (AgentObservation, error) {
	var result AgentObservation
	params, err := structParams(options)
	if err != nil {
		return result, err
	}
	agentWait(ctx, params, defaultObserveWait)
	err = p.call(ctx, "agent.observe", params, &result)
	return result, err
}

// AgentStep performs request.Action and observes the page afterwards in one
// call. It answers within 10s, sooner when ctx's deadline comes first (never
// under 50ms). Cancelling ctx while it runs asks the server to cancel the step.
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
	agentWait(ctx, params, defaultStepWait)
	if err := p.call(ctx, "agent.step", params, &result); err != nil {
		err = operationError(request.OperationID, OperationRecord{}, err)
		p.cancelIfAbandoned(ctx, request.OperationID, err)
		return result, err
	}
	return result, nil
}

func agentWait(ctx context.Context, params map[string]any, budget time.Duration) {
	if _, bounded := ctx.Deadline(); bounded {
		params["timeout_ms"] = max(minAgentWait, serverWait(ctx, budget)).Milliseconds()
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
