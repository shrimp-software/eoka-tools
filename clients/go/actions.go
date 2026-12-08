package eoka

import (
	"encoding/json"
	"strings"
	"time"
)

// Locator names the element an action or expectation targets. A plain string
// is a CSS selector; Text, Role, Label, Placeholder and ID build the other kinds,
// Named and Exact refine them, and ParseLocator reads the one-line
// "kind:value" form.
type Locator string

const locatorMark = "\x00"

type locatorQuery struct {
	Kind     string `json:"kind"`
	Selector string `json:"selector,omitempty"`
	Text     string `json:"text,omitempty"`
	Role     string `json:"role,omitempty"`
	Name     string `json:"name,omitempty"`
	Exact    bool   `json:"exact,omitempty"`
}

// CSS targets the first element matching a CSS selector.
func CSS(selector string) Locator { return Locator(selector) }

// Text targets the element whose visible text contains text, ignoring case and preferring
// interactive elements. Use Exact for a whole-text match.
func Text(text string) Locator { return queried(locatorQuery{Kind: "text", Text: text}) }

// Label targets the form control whose label contains text, ignoring case.
func Label(text string) Locator { return queried(locatorQuery{Kind: "label", Text: text}) }

// Placeholder targets the input whose placeholder matches.
func Placeholder(text string) Locator { return queried(locatorQuery{Kind: "placeholder", Text: text}) }

// ID targets the element with this id attribute.
func ID(id string) Locator { return marked("id:" + id) }

// Role targets an element by ARIA role, such as "button" or "dialog". Add an
// accessible name with Named.
func Role(role string) Locator { return queried(locatorQuery{Kind: "role", Role: role}) }

// Named narrows a Role locator to elements with this accessible name. Other
// locators are returned unchanged.
func (l Locator) Named(name string) Locator {
	query, ok := l.query()
	if !ok || query.Kind != "role" {
		return l
	}
	query.Name = name
	return queried(query)
}

// Exact makes a Text, Label or Role locator match the whole text or name
// instead of a substring. Other locators are returned unchanged.
func (l Locator) Exact() Locator {
	query, ok := l.query()
	if !ok || query.Kind == "placeholder" {
		return l
	}
	query.Exact = true
	return queried(query)
}

// ParseLocator reads the one-line form used by the CLI and scripts:
// "css:", "text:", "role:", "label:", "placeholder:" or "id:" followed by the
// value, where "role:button:Save" names the role and accessible name. A line
// without a known prefix is a CSS selector.
func ParseLocator(line string) Locator {
	kind, value, found := strings.Cut(line, ":")
	if !found {
		return CSS(line)
	}
	switch kind {
	case "css":
		return CSS(value)
	case "text":
		return Text(value)
	case "label":
		return Label(value)
	case "placeholder":
		return Placeholder(value)
	case "id":
		return ID(value)
	case "role":
		role, name, named := strings.Cut(value, ":")
		if named {
			return Role(role).Named(name)
		}
		return Role(role)
	}
	return CSS(line)
}

func marked(line string) Locator { return Locator(locatorMark + line) }

func queried(query locatorQuery) Locator {
	data, _ := json.Marshal(query)
	return marked(string(data))
}

func (l Locator) query() (locatorQuery, bool) {
	var query locatorQuery
	encoded, ok := strings.CutPrefix(string(l), locatorMark)
	if !ok || !strings.HasPrefix(encoded, "{") || json.Unmarshal([]byte(encoded), &query) != nil {
		return query, false
	}
	return query, true
}

// String returns the one-line form, such as "css:#save", "text:Sign in" or
// "role:button:Save". Exact matching has no one-line form and is not shown.
func (l Locator) String() string {
	if query, ok := l.query(); ok {
		switch query.Kind {
		case "role":
			if query.Name != "" {
				return "role:" + query.Role + ":" + query.Name
			}
			return "role:" + query.Role
		default:
			return query.Kind + ":" + query.Text
		}
	}
	if line, ok := strings.CutPrefix(string(l), locatorMark); ok {
		return line
	}
	return "css:" + string(l)
}

func (l Locator) MarshalJSON() ([]byte, error) {
	if query, ok := l.query(); ok {
		return json.Marshal(map[string]any{"query": query})
	}
	if line, ok := strings.CutPrefix(string(l), locatorMark); ok {
		return json.Marshal(line)
	}
	return json.Marshal(map[string]any{"query": locatorQuery{Kind: "css", Selector: string(l)}})
}

// Destination says which tab may satisfy an action's expectation.
type Destination string

const (
	// DestinationCurrent checks only the tab the action ran in. It is the default.
	DestinationCurrent Destination = "current"
	// DestinationNewTab checks a new tab the action opened.
	DestinationNewTab Destination = "new_tab"
	// DestinationCurrentOrNew checks this tab or one new tab the action opened.
	DestinationCurrentOrNew Destination = "current_or_new"
)

// InputMode chooses how Fill and Type enter text.
type InputMode string

const (
	// InputSequential types character by character, checking the field between characters. It is the default.
	InputSequential InputMode = "sequential"
	// InputBulk inserts the whole value at once.
	InputBulk InputMode = "bulk"
	// InputHuman sends trusted key events at irregular, human intervals.
	InputHuman InputMode = "human"
)

// Action is one browser action for Page.Do or Page.Perform. The structs in this
// package are the only implementations.
type Action interface {
	Kind() string
	isAction()
}

// Navigate loads URL in the page, optionally with a referrer and extra request headers.
type Navigate struct {
	URL      string
	Referrer string
	Headers  map[string]string
}

// History moves through session history: -1 is back, 1 is forward, 0 reloads.
type History struct{ Delta int }

// Click clicks Target. Human moves the pointer along a human path first; Double double-clicks.
type Click struct {
	Target Locator
	Human  bool
	Double bool
}

// Hover moves the pointer over Target.
type Hover struct {
	Target Locator
	Human  bool
}

// Fill replaces the value of an input, textarea or editable element.
type Fill struct {
	Target Locator
	Value  string
	Mode   InputMode
}

// Type types Text into the focused editable Target without clearing it first.
type Type struct {
	Target Locator
	Text   string
	Mode   InputMode
}

// Select chooses options of a select element by value.
type Select struct {
	Target Locator
	Values []string
}

// SelectOption chooses one option of a select element by value.
type SelectOption struct {
	Target Locator
	Value  string
}

// Upload sets the files of a file input. Paths are read by eoka-server.
type Upload struct {
	Target Locator
	Files  []string
}

// PressKey presses one key, such as "Enter" or "Control+A".
type PressKey struct{ Key string }

// Submit submits the form that contains Target.
type Submit struct{ Target Locator }

// Focus focuses Target.
type Focus struct{ Target Locator }

// ScrollIntoView scrolls Target into the viewport.
type ScrollIntoView struct{ Target Locator }

// Drag presses on Target and moves the pointer by DX, DY pixels before releasing.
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

// ActionOption configures one action call. Use the option functions in this
// package, or an ActionOptions value for several at once.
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
	if o.Timeout > 0 {
		c.options.Timeout = o.Timeout
	}
	if o.Expect != nil {
		c.options.Expect = o.Expect
	}
	if o.WaitForTarget != nil {
		c.options.WaitForTarget = o.WaitForTarget
	}
}

// Expect sets the condition that proves the action worked. Click, Type, PressKey,
// Submit and Drag require one; other actions verify their own result.
func Expect(expectation *Expectation) ActionOption {
	return actionOption(func(c *actionConfig) { c.options.Expect = expectation })
}

// Timeout bounds the whole action, from locating the target to verification.
// Zero or a negative duration keeps the default of 30s or the context deadline.
func Timeout(timeout time.Duration) ActionOption {
	return actionOption(func(c *actionConfig) {
		if timeout > 0 {
			c.options.Timeout = timeout
		}
	})
}

// InNewTab expects the action to open a new tab and verifies the expectation there.
func InNewTab() ActionOption {
	return actionOption(func(c *actionConfig) { c.options.Destination = DestinationNewTab })
}

// InCurrentOrNewTab verifies the expectation in this tab or a tab the action opened.
func InCurrentOrNewTab() ActionOption {
	return actionOption(func(c *actionConfig) { c.options.Destination = DestinationCurrentOrNew })
}

// NoWaitForTarget fails at once when the target is missing instead of waiting for it.
func NoWaitForTarget() ActionOption {
	return actionOption(func(c *actionConfig) {
		wait := false
		c.options.WaitForTarget = &wait
	})
}

// Human makes clicks and hovers follow a human pointer path and makes Fill and
// Type use InputHuman, unless WithInputMode says otherwise.
func Human() ActionOption {
	return actionOption(func(c *actionConfig) { c.human = true })
}

// WithInputMode sets how Fill and Type enter text.
func WithInputMode(mode InputMode) ActionOption {
	return actionOption(func(c *actionConfig) { c.mode = mode })
}

// WithOperationID sets the operation ID, so a caller can recover the action's
// record with Browser.Operation after a lost reply. IDs come from NewOperationID.
func WithOperationID(id string) ActionOption {
	return actionOption(func(c *actionConfig) { c.operationID = id })
}

func (c actionConfig) shape(action Action) Action {
	switch a := action.(type) {
	case Click:
		a.Human = a.Human || c.human
		return a
	case Hover:
		a.Human = a.Human || c.human
		return a
	case Fill:
		if a.Mode == "" {
			a.Mode = c.inputMode()
		}
		return a
	case Type:
		if a.Mode == "" {
			a.Mode = c.inputMode()
		}
		return a
	}
	return action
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

// Outcome says whether an action's completion was proven.
type Outcome string

const (
	// OutcomeNotDispatched means no input reached the page; the action can be retried.
	OutcomeNotDispatched Outcome = "not_dispatched"
	// OutcomeUnknown means input may have reached the page but completion was not proven.
	OutcomeUnknown Outcome = "outcome_unknown"
	// OutcomeVerifiedComplete means the expectation or the action's own check held.
	OutcomeVerifiedComplete Outcome = "verified_complete"
)

// DispatchState says whether the action's input was sent to Chrome.
type DispatchState string

const (
	// DispatchNotSent means nothing was sent.
	DispatchNotSent DispatchState = "not_sent"
	// DispatchMayHaveBeenSent means the send was interrupted and may have landed.
	DispatchMayHaveBeenSent DispatchState = "may_have_been_sent"
	// DispatchAcknowledged means Chrome acknowledged the input.
	DispatchAcknowledged DispatchState = "acknowledged"
)

// OperationState is the lifecycle state of a durable operation record.
type OperationState string

const (
	// OperationRunningState means the action is still running.
	OperationRunningState OperationState = "running"
	// OperationFinishedState means the action ended; see Outcome and ErrorCode.
	OperationFinishedState OperationState = "finished"
	// OperationInterruptedState means the server stopped before the action ended.
	OperationInterruptedState OperationState = "interrupted"
	// OperationExpiredState means the record outlived its retention and its result is gone.
	OperationExpiredState OperationState = "expired"
)

// Receipt is the evidence for one action. It never contains input values or page text.
type Receipt struct {
	// Action is the action kind, such as "click".
	Action   string        `json:"action"`
	Outcome  Outcome       `json:"outcome"`
	Dispatch DispatchState `json:"dispatch"`
	// Verification names the check that proved completion, when one did.
	Verification string `json:"verification,omitempty"`
	// Effect names what a click without an expectation was seen to do.
	Effect string `json:"effect,omitempty"`
	// AlreadySatisfied is true when the expectation held before dispatch.
	AlreadySatisfied bool `json:"already_satisfied"`
	// PreparationMayHaveExecuted is true when scrolling or focusing may have run.
	PreparationMayHaveExecuted bool `json:"preparation_may_have_executed"`
	// CleanupPending is true when held keys or buttons were not yet released.
	CleanupPending bool `json:"cleanup_pending"`
	// TargetID is the tab the action ran in.
	TargetID string `json:"target_id"`
	// DestinationTargetID is the tab the action opened, with InNewTab.
	DestinationTargetID string `json:"destination_target_id,omitempty"`
	// DownloadGUID identifies a download the action started.
	DownloadGUID string `json:"download_guid,omitempty"`
	StartedAtMS  uint64 `json:"started_at_ms"`
	FinishedAtMS uint64 `json:"finished_at_ms"`
	ElapsedMS    uint64 `json:"elapsed_ms"`
}

// Elapsed is how long the action took.
func (r Receipt) Elapsed() time.Duration {
	return time.Duration(r.ElapsedMS) * time.Millisecond
}

// StartedAt is when the action started.
func (r Receipt) StartedAt() time.Time {
	return time.UnixMilli(int64(r.StartedAtMS))
}
