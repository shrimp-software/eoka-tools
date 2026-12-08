package eoka

import (
	"encoding/json"
	"strings"
	"time"
)

type Locator string

func CSS(selector string) Locator { return Locator("css:" + selector) }

func Text(text string) Locator { return Locator("text:" + text) }

func Label(text string) Locator { return Locator("label:" + text) }

func Placeholder(text string) Locator { return Locator("placeholder:" + text) }

func ID(id string) Locator { return Locator("id:" + id) }

func Role(role string, name ...string) Locator {
	if len(name) == 0 || name[0] == "" {
		return Locator("role:" + role)
	}
	return Locator("role:" + role + ":" + strings.Join(name, " "))
}

var locatorPrefixes = []string{"css:", "text:", "role:", "label:", "placeholder:", "id:"}

func (l Locator) MarshalJSON() ([]byte, error) {
	for _, prefix := range locatorPrefixes {
		if strings.HasPrefix(string(l), prefix) {
			return json.Marshal(string(l))
		}
	}
	return json.Marshal(map[string]any{"query": map[string]any{"kind": "css", "selector": string(l)}})
}

type InputMode string

const (
	InputSequential InputMode = "sequential"
	InputBulk       InputMode = "bulk"
	InputHuman      InputMode = "human"
)

type Action interface {
	Kind() string
	isAction()
}

type Navigate struct {
	URL      string
	Referrer string
	Headers  map[string]string
}

type History struct{ Delta int }

type Click struct {
	Target Locator
	Human  bool
	Double bool
}

type Hover struct {
	Target Locator
	Human  bool
}

type Fill struct {
	Target Locator
	Value  string
	Mode   InputMode
}

type Type struct {
	Target Locator
	Text   string
	Mode   InputMode
}

type Select struct {
	Target Locator
	Values []string
}

type SelectOption struct {
	Target Locator
	Value  string
}

type Upload struct {
	Target Locator
	Files  []string
}

type PressKey struct{ Key string }

type Submit struct{ Target Locator }

type Focus struct{ Target Locator }

type ScrollIntoView struct{ Target Locator }

type Drag struct {
	Target Locator
	DX, DY float64
}

func (a Navigate) Kind() string {
	if len(a.Headers) != 0 {
		return "navigate_with_headers"
	}
	return "navigate"
}
func (History) Kind() string { return "history" }
func (Click) Kind() string   { return "click" }
func (Hover) Kind() string   { return "hover" }
func (Fill) Kind() string    { return "fill" }
func (a Type) Kind() string {
	if a.Target == "" {
		return "insert_text"
	}
	return "type"
}
func (Select) Kind() string         { return "select" }
func (SelectOption) Kind() string   { return "select_option" }
func (Upload) Kind() string         { return "upload" }
func (PressKey) Kind() string       { return "press_key" }
func (Submit) Kind() string         { return "submit" }
func (Focus) Kind() string          { return "focus" }
func (ScrollIntoView) Kind() string { return "scroll_into_view" }
func (Drag) Kind() string           { return "drag" }

func (Navigate) isAction()       {}
func (History) isAction()        {}
func (Click) isAction()          {}
func (Hover) isAction()          {}
func (Fill) isAction()           {}
func (Type) isAction()           {}
func (Select) isAction()         {}
func (SelectOption) isAction()   {}
func (Upload) isAction()         {}
func (PressKey) isAction()       {}
func (Submit) isAction()         {}
func (Focus) isAction()          {}
func (ScrollIntoView) isAction() {}
func (Drag) isAction()           {}

func actionFields(action Action) map[string]any {
	fields := map[string]any{"kind": action.Kind()}
	switch a := action.(type) {
	case Navigate:
		fields["url"] = a.URL
		if len(a.Headers) != 0 {
			fields["headers"] = a.Headers
		} else if a.Referrer != "" {
			fields["referrer"] = a.Referrer
		}
	case History:
		fields["delta"] = a.Delta
	case Click:
		fields["target"] = a.Target
		if a.Human {
			fields["human"] = true
		}
		if a.Double {
			fields["double"] = true
		}
	case Hover:
		fields["target"] = a.Target
		if a.Human {
			fields["human"] = true
		}
	case Fill:
		fields["target"] = a.Target
		fields["value"] = a.Value
		fields["input_mode"] = orSequential(a.Mode)
	case Type:
		fields["text"] = a.Text
		if a.Target != "" {
			fields["target"] = a.Target
			fields["input_mode"] = orSequential(a.Mode)
		}
	case Select:
		fields["target"] = a.Target
		fields["values"] = nonNil(a.Values)
	case SelectOption:
		fields["target"] = a.Target
		fields["value"] = a.Value
	case Upload:
		fields["target"] = a.Target
		fields["files"] = nonNil(a.Files)
	case PressKey:
		fields["key"] = a.Key
	case Submit:
		fields["target"] = a.Target
	case Focus:
		fields["target"] = a.Target
	case ScrollIntoView:
		fields["target"] = a.Target
	case Drag:
		fields["target"] = a.Target
		fields["dx"] = a.DX
		fields["dy"] = a.DY
	}
	return fields
}

func (a Navigate) MarshalJSON() ([]byte, error)       { return json.Marshal(actionFields(a)) }
func (a History) MarshalJSON() ([]byte, error)        { return json.Marshal(actionFields(a)) }
func (a Click) MarshalJSON() ([]byte, error)          { return json.Marshal(actionFields(a)) }
func (a Hover) MarshalJSON() ([]byte, error)          { return json.Marshal(actionFields(a)) }
func (a Fill) MarshalJSON() ([]byte, error)           { return json.Marshal(actionFields(a)) }
func (a Type) MarshalJSON() ([]byte, error)           { return json.Marshal(actionFields(a)) }
func (a Select) MarshalJSON() ([]byte, error)         { return json.Marshal(actionFields(a)) }
func (a SelectOption) MarshalJSON() ([]byte, error)   { return json.Marshal(actionFields(a)) }
func (a Upload) MarshalJSON() ([]byte, error)         { return json.Marshal(actionFields(a)) }
func (a PressKey) MarshalJSON() ([]byte, error)       { return json.Marshal(actionFields(a)) }
func (a Submit) MarshalJSON() ([]byte, error)         { return json.Marshal(actionFields(a)) }
func (a Focus) MarshalJSON() ([]byte, error)          { return json.Marshal(actionFields(a)) }
func (a ScrollIntoView) MarshalJSON() ([]byte, error) { return json.Marshal(actionFields(a)) }
func (a Drag) MarshalJSON() ([]byte, error)           { return json.Marshal(actionFields(a)) }

func orSequential(mode InputMode) InputMode {
	if mode == "" {
		return InputSequential
	}
	return mode
}

func nonNil(values []string) []string {
	if values == nil {
		return []string{}
	}
	return values
}

type ActionOption interface {
	applyAction(*actionConfig)
}

type actionConfig struct {
	options     ActionOptions
	operationID string
	human       bool
	mode        InputMode
}

type actionOption func(*actionConfig)

func (f actionOption) applyAction(c *actionConfig) { f(c) }

func (o ActionOptions) applyAction(c *actionConfig) {
	if o.Destination != "" {
		c.options.Destination = o.Destination
	}
	if o.TimeoutMS != 0 {
		c.options.TimeoutMS = o.TimeoutMS
	}
	if o.Expect != nil {
		c.options.Expect = o.Expect
	}
	if o.WaitForTarget != nil {
		c.options.WaitForTarget = o.WaitForTarget
	}
}

func Expect(expectation *Expectation) ActionOption {
	return actionOption(func(c *actionConfig) { c.options.Expect = expectation })
}

func Timeout(timeout time.Duration) ActionOption {
	return actionOption(func(c *actionConfig) { c.options.TimeoutMS = uint64(max(time.Millisecond, timeout).Milliseconds()) })
}

func InNewTab() ActionOption {
	return actionOption(func(c *actionConfig) { c.options.Destination = "new_tab" })
}

func InCurrentOrNewTab() ActionOption {
	return actionOption(func(c *actionConfig) { c.options.Destination = "current_or_new" })
}

func NoWaitForTarget() ActionOption {
	return actionOption(func(c *actionConfig) {
		wait := false
		c.options.WaitForTarget = &wait
	})
}

func Human() ActionOption {
	return actionOption(func(c *actionConfig) { c.human = true })
}

func WithInputMode(mode InputMode) ActionOption {
	return actionOption(func(c *actionConfig) { c.mode = mode })
}

func WithOperationID(id string) ActionOption {
	return actionOption(func(c *actionConfig) { c.operationID = id })
}

func (c actionConfig) inputMode() InputMode {
	if c.mode != "" {
		return c.mode
	}
	if c.human {
		return InputHuman
	}
	return InputSequential
}

func configure(options []ActionOption) actionConfig {
	var config actionConfig
	for _, option := range options {
		if option != nil {
			option.applyAction(&config)
		}
	}
	return config
}

type Outcome string

const (
	OutcomeNotDispatched    Outcome = "not_dispatched"
	OutcomeUnknown          Outcome = "outcome_unknown"
	OutcomeVerifiedComplete Outcome = "verified_complete"
)

type DispatchState string

const (
	DispatchNotSent         DispatchState = "not_sent"
	DispatchMayHaveBeenSent DispatchState = "may_have_been_sent"
	DispatchAcknowledged    DispatchState = "acknowledged"
)

type OperationState string

const (
	OperationRunningState  OperationState = "running"
	OperationFinishedState OperationState = "finished"
)

type Receipt struct {
	Action                     string        `json:"action"`
	Outcome                    Outcome       `json:"outcome"`
	Dispatch                   DispatchState `json:"dispatch"`
	Verification               string        `json:"verification,omitempty"`
	Effect                     string        `json:"effect,omitempty"`
	AlreadySatisfied           bool          `json:"already_satisfied"`
	PreparationMayHaveExecuted bool          `json:"preparation_may_have_executed"`
	CleanupPending             bool          `json:"cleanup_pending"`
	TargetID                   string        `json:"target_id"`
	DestinationTargetID        string        `json:"destination_target_id,omitempty"`
	DownloadGUID               string        `json:"download_guid,omitempty"`
	StartedAtMS                uint64        `json:"started_at_ms"`
	FinishedAtMS               uint64        `json:"finished_at_ms"`
	ElapsedMS                  uint64        `json:"elapsed_ms"`
}

func (r Receipt) Elapsed() time.Duration {
	return time.Duration(r.ElapsedMS) * time.Millisecond
}

func (r Receipt) StartedAt() time.Time {
	return time.UnixMilli(int64(r.StartedAtMS))
}
