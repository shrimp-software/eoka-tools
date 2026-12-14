package eoka

import (
	"context"
	"encoding/json"
	"errors"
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
	Cursor string `json:"cursor,omitempty"`
	// Role keeps only controls with this ARIA role.
	Role string `json:"role,omitempty"`
	// Name keeps only controls whose accessible name contains this text.
	Name string `json:"name,omitempty"`
	// MaxControls caps the controls returned (server default when zero).
	MaxControls int `json:"max_controls,omitempty"`
}

// AgentStepRequest runs one action and then observes the page, for agent loops.
type AgentStepRequest struct {
	// Destination says which tab may satisfy the expectation.
	Destination Destination `json:"destination,omitempty"`
	// OperationID is your own operation ID; one is generated when empty.
	OperationID string `json:"operation_id,omitempty"`
	// Action is the action to run; targets are control IDs or one-line locators.
	Action AgentAction `json:"action"`
	// Mode is AgentVerify (default) or AgentExplore.
	Mode AgentMode `json:"mode,omitempty"`
	// Expect proves the action worked; required in verify mode for clicks, typing and key presses.
	Expect *Expectation `json:"expect,omitempty"`
	// ActionTimeout bounds the action within the step; zero ends it when the
	// step's response is due.
	ActionTimeout time.Duration `json:"-"`
	// MaxControls caps the controls in the observation that follows.
	MaxControls int `json:"max_controls,omitempty"`
}

// MarshalJSON encodes the request in the wire form, durations in milliseconds.
// Action must be one that agent.step accepts: Click (not Human or Double),
// Fill, Type with a Target, Focus, Select with one value, SelectOption, Hover,
// ScrollIntoView, PressKey, Navigate without Referrer or Headers, and History
// -1 or 1. Targets travel in their one-line form, so Exact, Nth and InFrame do
// not apply; anything else fails with CodeInvalidParams before sending.
func (r AgentStepRequest) MarshalJSON() ([]byte, error) {
	if r.MaxControls < 0 {
		return nil, invalidArgument("AgentStepRequest.MaxControls must not be negative; leave it zero for the server default")
	}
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
	// Focused reports whether the control has focus.
	Focused bool `json:"focused"`
	// Editable reports whether the control takes text.
	Editable bool `json:"editable"`
	// Readonly reports whether the control is read-only.
	Readonly bool `json:"readonly"`
	// Required reports whether the control must be filled.
	Required bool `json:"required"`
	// Invalid reports whether the control fails validation.
	Invalid bool `json:"invalid"`
	// ValidationMessage is the browser's validation message, when invalid.
	ValidationMessage *string `json:"validation_message"`
	// Target is the control's ref (@eN) for AgentStep, or CSS(Target) in any page
	// action, until the page navigates.
	Target string `json:"target"`
	// Role is the control's ARIA role.
	Role string `json:"role"`
	// Name is the control's accessible name.
	Name string `json:"name"`
	// Disabled reports whether the control is disabled.
	Disabled bool `json:"disabled"`
	// Checked is the checked state of a checkbox, radio or switch.
	Checked *bool `json:"checked"`
	// Expanded is the expanded state of a disclosure control.
	Expanded *bool `json:"expanded"`
	// Value is the current value of a text field, select or slider, when
	// it has one. A password shows one bullet per character.
	Value *string `json:"value,omitempty"`
	// Options are the option labels of a native select, in order.
	Options []string `json:"options,omitempty"`
	// Frame names the frame the control is in, when not the main frame.
	Frame *string `json:"frame,omitempty"`
}

// AgentFrame is a frame's text summary inside an observation.
type AgentFrame struct {
	// URL is the frame's address.
	URL string `json:"url"`
	// Title is the document title.
	Title string `json:"title"`
	// Headings are the visible headings, in order.
	Headings []string `json:"headings"`
	// Messages are visible alerts and status messages.
	Messages []string `json:"messages"`
	// TextExcerpt is the start of the visible text.
	TextExcerpt string `json:"text_excerpt"`
	// Truncated reports whether the excerpt was cut.
	Truncated bool `json:"truncated"`
}

// AgentPage is the observed page's summary: its frame summary plus the tab,
// document.readyState and child frames.
type AgentPage struct {
	AgentFrame
	// TabID is the tab's ID.
	TabID string `json:"tab_id"`
	// ReadyState is the document's readyState.
	ReadyState string `json:"ready_state"`
	// Frames are the page's child frames.
	Frames []AgentFrame `json:"frames,omitempty"`
}

// AgentTab is an open tab in an observation; Selected marks the observed one.
type AgentTab struct {
	// ID is the tab's ID.
	ID string `json:"id"`
	// Selected reports whether this is the observed tab.
	Selected bool `json:"selected"`
	// Title is the tab's document title.
	Title string `json:"title"`
	// URL is the tab's address.
	URL string `json:"url"`
}

// AgentObservation is a compact, paged snapshot of a page's controls and tabs.
type AgentObservation struct {
	// NextCursor continues the control list in AgentObserveOptions.Cursor when more remain.
	NextCursor *string `json:"next_cursor"`
	// TotalControls counts every matching control, including those not returned.
	TotalControls int `json:"total_controls"`
	// ObservationID identifies this observation.
	ObservationID string `json:"observation_id"`
	// TabID is the observed tab.
	TabID string `json:"tab_id"`
	// Page describes the observed page and its frames.
	Page *AgentPage `json:"page"`
	// Tabs lists every open tab.
	Tabs []AgentTab `json:"tabs"`
	// Controls are the interactive controls, at most MaxControls of them.
	Controls []AgentControl `json:"controls"`
	// Truncated reports whether controls were left out.
	Truncated bool `json:"truncated"`
	// Warnings note anything that limited the observation.
	Warnings []string `json:"warnings"`
}

// AgentStepResult is the action's record or error and the observation after it.
type AgentStepResult struct {
	// Status says how the step ended.
	Status string `json:"status"`
	// OperationID identifies the step's operation, for Browser.Operation.
	OperationID string `json:"operation_id"`
	// Operation is the action's record, when it ran.
	Operation *OperationRecord `json:"operation"`
	// OperationError explains why the action failed, when it did.
	OperationError *ErrorDetail `json:"operation_error"`
	// Observation is the page after the action.
	Observation *AgentObservation `json:"observation"`
	// Changes is what the step changed on the same document since the tab's
	// previous observation; nil after a navigation, so read Observation.
	Changes *AgentChanges `json:"changes,omitempty"`
	// ObservationError explains why the page could not be observed.
	ObservationError *string `json:"observation_error"`
}

// AgentChanges is what a step changed on the same document, compared with
// the tab's previous observation.
type AgentChanges struct {
	// URL is the new address, when it changed.
	URL *string `json:"url,omitempty"`
	// Title is the new document title, when it changed.
	Title *string `json:"title,omitempty"`
	// Headings are headings that appeared.
	Headings []string `json:"headings,omitempty"`
	// Messages are alerts and status messages that appeared.
	Messages []string `json:"messages,omitempty"`
	// Text is page text that appeared or changed, without the unchanged text around it.
	Text *string `json:"text,omitempty"`
	// Added are controls that appeared.
	Added []AgentControl `json:"added,omitempty"`
	// Changed are controls whose state or name changed, as they are now.
	Changed []AgentControl `json:"changed,omitempty"`
	// Removed are the targets of controls that are gone.
	Removed []string `json:"removed,omitempty"`
	// TotalControls is the new control count, when it changed.
	TotalControls *int `json:"total_controls,omitempty"`
	// Tabs lists the open tabs, when they changed.
	Tabs []AgentTab `json:"tabs,omitempty"`
}

// AgentObserve returns the page's interactive controls, for agents choosing
// the next action. It waits up to 3s for the page to settle, less when ctx's
// deadline comes sooner (never under 50ms).
func (p *Page) AgentObserve(ctx context.Context, options AgentObserveOptions) (AgentObservation, error) {
	var result AgentObservation
	if options.MaxControls < 0 {
		return result, &notSent{invalidArgument("AgentObserveOptions.MaxControls must not be negative; leave it zero for the server default")}
	}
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
		var failure *Error
		if errors.As(err, &failure) {
			return nil, &notSent{failure}
		}
		return nil, &notSent{sdkError(ClassInvalidParams, CodeInvalidParams, err, "encoding the request")}
	}
	var params map[string]any
	err = json.Unmarshal(data, &params)
	return params, err
}
