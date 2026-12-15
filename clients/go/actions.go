package eoka

import (
	"context"
	"encoding/json"
	"fmt"
	"strings"
	"time"
)

// Locator names the element an action or expectation targets. Build one with
// CSS, Text, Role, Label, Placeholder, ID or ParseLocator; refine Role with
// Named and Text, Label or Role with Exact. The zero Locator is invalid.
type Locator struct {
	css      string
	line     string
	query    locatorQuery
	misuse   string
	index    uint
	hasIndex bool
	frameID  string
	hasValue bool
}

type locatorQuery struct {
	Kind     string `json:"kind"`
	Selector string `json:"selector,omitempty"`
	Text     string `json:"text,omitempty"`
	Role     string `json:"role,omitempty"`
	Name     string `json:"name,omitempty"`
	Exact    bool   `json:"exact,omitempty"`
}

// CSS targets the first element matching a CSS selector.
func CSS(selector string) Locator { return Locator{css: selector, hasValue: true} }

// Text targets the element whose visible text contains text, ignoring case and
// preferring interactive elements. Use Exact for a whole-text match.
func Text(text string) Locator { return queried(locatorQuery{Kind: "text", Text: text}) }

// Label targets the form control whose label contains text, ignoring case.
func Label(text string) Locator { return queried(locatorQuery{Kind: "label", Text: text}) }

// Placeholder targets the input whose placeholder matches.
func Placeholder(text string) Locator { return queried(locatorQuery{Kind: "placeholder", Text: text}) }

// ID targets the element with this id attribute.
func ID(id string) Locator { return Locator{line: "id:" + id, hasValue: true} }

// Role targets an element by ARIA role, such as "button" or "dialog". Add an
// accessible name with Named.
func Role(role string) Locator { return queried(locatorQuery{Kind: "role", Role: role}) }

// Named narrows a Role locator to elements with this accessible name. On any
// other locator it makes the action fail with CodeInvalidParams before sending.
func (l Locator) Named(name string) Locator {
	if l.query.Kind != "role" {
		l.misuse = "Named applies only to Role locators, not " + l.String()
		return l
	}
	l.query.Name = name
	return l
}

// Exact makes a Text, Label or Role locator match the whole text or name
// instead of a substring. On any other locator it makes the action fail with
// CodeInvalidParams before sending.
func (l Locator) Exact() Locator {
	switch l.query.Kind {
	case "text", "label", "role":
		l.query.Exact = true
	default:
		l.misuse = "Exact applies only to Text, Label and Role locators, not " + l.String()
	}
	return l
}

// Nth picks the match at index i (0 is the first, in document order) when the
// locator matches several elements.
func (l Locator) Nth(i uint) Locator {
	l.index, l.hasIndex = i, true
	return l
}

// InFrame searches only the frame with this ID, as the "frames" operation
// (ops.Client.Frames) reports it, instead of the page and then its child
// frames.
func (l Locator) InFrame(frameID string) Locator {
	l.frameID = frameID
	return l
}

// ParseLocator reads the one-line form used by the CLI and scripts: "css:",
// "text:", "role:", "label:", "placeholder:" or "id:" followed by the value,
// where "role:button:Save" names the role and accessible name. "text=",
// "label=" and "role=" are the exact forms ("role=button:Save" matches the
// whole name), so ParseLocator reads back what Locator.String writes. A line
// without a known prefix fails with CodeInvalidParams, as it does in the eoka
// CLI: "#save" could be CSS or text, so write "css:#save". An
// AgentControl.Target such as "@e3" is not a locator; pass it to AgentStep.
func ParseLocator(line string) (Locator, error) {
	if strings.HasPrefix(line, "@") {
		return Locator{}, invalidArgument("%q is a control target from AgentObserve; pass it to AgentStep, or write a locator such as role:button:Save here", line)
	}
	for _, kind := range []string{"text", "label", "role"} {
		if value, exact := strings.CutPrefix(line, kind+"="); exact {
			locator, err := ParseLocator(kind + ":" + value)
			return locator.Exact(), err
		}
	}
	kind, value, _ := strings.Cut(line, ":")
	switch kind {
	case "css":
		return CSS(value), nil
	case "text":
		return Text(value), nil
	case "label":
		return Label(value), nil
	case "placeholder":
		return Placeholder(value), nil
	case "id":
		return ID(value), nil
	case "role":
		role, name, named := strings.Cut(value, ":")
		if named {
			return Role(role).Named(name), nil
		}
		return Role(role), nil
	}
	return Locator{}, invalidArgument("locator %q has no known prefix; write css:, text:, role:, label:, placeholder: or id: before the value", line)
}

func queried(query locatorQuery) Locator { return Locator{query: query, hasValue: true} }

// IsZero reports whether l was never built.
func (l Locator) IsZero() bool { return !l.hasValue }

// String returns the one-line form, such as "css:#save", "text:Sign in" or
// "role:button:Save", with "=" in place of the first ":" for an exact match
// ("text=Sign in"). ParseLocator reads it back. The one-line form has no
// place for Nth or InFrame, so String leaves them out.
func (l Locator) String() string {
	var line string
	switch {
	case !l.hasValue:
		return "(zero Locator)"
	case l.query.Kind == "role" && l.query.Name != "":
		line = "role:" + l.query.Role + ":" + l.query.Name
	case l.query.Kind == "role":
		line = "role:" + l.query.Role
	case l.query.Kind != "":
		line = l.query.Kind + ":" + l.query.Text
	case l.line != "":
		line = l.line
	default:
		line = "css:" + l.css
	}
	if l.query.Exact {
		line = strings.Replace(line, ":", "=", 1)
	}
	return line
}

// Format returns the one-line form, like String, but fails with
// CodeInvalidParams for a zero or misused Locator and for one with Nth or
// InFrame, which the line has no place for. ParseLocator(l.Format()) gives l
// back.
func (l Locator) Format() (string, error) {
	switch {
	case !l.hasValue:
		return "", invalidArgument("a zero Locator has no one-line form")
	case l.misuse != "":
		return "", invalidArgument("%s", l.misuse)
	case l.hasIndex || l.frameID != "":
		return "", invalidArgument("the one-line locator form has no place for Nth or InFrame: %s", l.String())
	}
	return l.String(), nil
}

// MarshalJSON encodes the protocol's locator form. A zero or misused Locator
// fails with CodeInvalidParams.
func (l Locator) MarshalJSON() ([]byte, error) {
	switch {
	case !l.hasValue:
		return nil, invalidArgument("a target Locator is empty; build one with eoka.CSS, eoka.Text, eoka.Role or eoka.Label")
	case l.misuse != "":
		return nil, invalidArgument("%s", l.misuse)
	case l.line != "" && !l.hasIndex && l.frameID == "":
		return json.Marshal(l.line)
	}
	query := l.query
	switch {
	case query.Kind != "":
	case l.line != "":
		id := strings.TrimPrefix(l.line, "id:")
		query = locatorQuery{Kind: "css", Selector: `[id="` + strings.NewReplacer(`\`, `\\`, `"`, `\"`).Replace(id) + `"]`}
	default:
		query = locatorQuery{Kind: "css", Selector: l.css}
	}
	var index *uint
	if l.hasIndex {
		index = &l.index
	}
	return json.Marshal(struct {
		Query   locatorQuery `json:"query"`
		Index   *uint        `json:"index,omitempty"`
		FrameID string       `json:"frame_id,omitempty"`
	}{query, index, l.frameID})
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
	// InputSequential types character by character at machine speed, checking the field between characters. It is the default without stealth.
	InputSequential InputMode = "sequential"
	// InputBulk inserts the whole value at once.
	InputBulk InputMode = "bulk"
	// InputHuman clicks the field and types at a person's irregular pace. It is the default with stealth.
	InputHuman InputMode = "human"
)

// Action is one browser action for Page.Do or Page.Perform. The structs in this
// package are the only implementations. Click, Type, PressKey, Submit and Drag
// become Actions only through their Expecting method, so Do and Perform cannot
// send them without the expectation that proves they worked.
type Action interface {
	AgentAction
	isAction()
}

// AgentAction is an action AgentStepRequest can carry: every Action, plus
// Click, Type, PressKey, Submit and Drag, which agent.step verifies by observing.
type AgentAction interface {
	// Kind returns the wire action kind, such as "click" or "navigate".
	Kind() string
	isAgentAction()
}

type expectingAction struct {
	action AgentAction
	expect *Expectation
}

func (a expectingAction) Kind() string                 { return a.action.Kind() }
func (expectingAction) isAction()                      {}
func (expectingAction) isAgentAction()                 {}
func (a expectingAction) MarshalJSON() ([]byte, error) { return json.Marshal(a.action) }

// Expecting makes the click an Action for Do and Perform, verified by expect.
func (a Click) Expecting(expect *Expectation) Action { return expectingAction{a, expect} }

// Expecting makes the typing an Action for Do and Perform, verified by expect.
func (a Type) Expecting(expect *Expectation) Action { return expectingAction{a, expect} }

// Expecting makes the key press an Action for Do and Perform, verified by expect.
func (a PressKey) Expecting(expect *Expectation) Action { return expectingAction{a, expect} }

// Expecting makes the submit an Action for Do and Perform, verified by expect.
func (a Submit) Expecting(expect *Expectation) Action { return expectingAction{a, expect} }

// Expecting makes the drag an Action for Do and Perform, verified by expect.
func (a Drag) Expecting(expect *Expectation) Action { return expectingAction{a, expect} }

// Navigate loads URL in the page, optionally with a referrer or with extra
// request headers (not both: put the referrer in Headers as "Referer").
type Navigate struct {
	// URL is the address to load.
	URL string
	// Referrer is sent as the Referer of the navigation.
	Referrer string
	// Headers are extra request headers for this navigation only.
	Headers map[string]string
}

// History moves through session history: -1 is back, 1 is forward, 0 reloads.
type History struct {
	// Delta moves through history: -1 back, 1 forward, 0 reload.
	Delta int
}

// Click clicks Target. Human moves the pointer along a human path first; Double double-clicks.
type Click struct {
	// Target is the element to click.
	Target Locator
	// Human moves the pointer along a human path and clicks with human timing.
	Human bool
	// Double sends a double click.
	Double bool
}

// Hover moves the pointer over Target.
type Hover struct {
	// Target is the element to hover.
	Target Locator
	// Human moves the pointer along a human path.
	Human bool
}

// Fill replaces the value of an input, textarea or editable element.
type Fill struct {
	// Target is the input, textarea or editable element to fill.
	Target Locator
	// Value replaces the element's current value.
	Value string
	// Mode is how the text is entered; zero is the session's default,
	// InputHuman with stealth and InputSequential without.
	Mode InputMode
}

// Type types Text into the focused editable Target without clearing it first.
type Type struct {
	// Target is the element to type into; zero types into the focused element.
	Target Locator
	// Text is typed after the current value.
	Text string
	// Mode is how the text is entered; zero is the session's default,
	// InputHuman with stealth and InputSequential without.
	Mode InputMode
}

// Select chooses options of a select element by value.
type Select struct {
	// Target is the select element.
	Target Locator
	// Values are the option values to select (several for a multiple select).
	Values []string
}

// SelectOption chooses one option of a select element by value, falling back
// to the option whose visible label is exactly Value. Page.Select sends Select,
// which matches values only.
type SelectOption struct {
	// Target is the select element.
	Target Locator
	// Value is the option value, or its label when no value matches.
	Value string
}

// SelectText chooses the option of a select element whose visible label is Text.
type SelectText struct {
	// Target is the select element.
	Target Locator
	// Text is the visible label of the option to select.
	Text string
}

// Upload sets the files of a file input. Paths are read by eoka-server.
type Upload struct {
	// Target is the file input.
	Target Locator
	// Files are the paths of the files to attach.
	Files []string
}

// PressKey presses one key, such as "Enter" or "Control+A".
type PressKey struct {
	// Key is the key to press, such as "Enter" or "Tab".
	Key string
}

// Submit submits the form that contains Target.
type Submit struct {
	// Target is the form, or an element inside it, to submit.
	Target Locator
}

// Focus focuses Target.
type Focus struct {
	// Target is the element to focus.
	Target Locator
}

// ScrollIntoView scrolls Target into the viewport.
type ScrollIntoView struct {
	// Target is the element to scroll into view.
	Target Locator
}

// Drag presses on Target and moves the pointer by DX, DY pixels before releasing.
type Drag struct {
	// Target is the element to press and drag.
	Target Locator
	// DX is the horizontal distance to drag, in CSS pixels.
	DX, DY float64
}

// Kind returns "navigate", or "navigate_with_headers" when Headers is set.
func (a Navigate) Kind() string {
	if len(a.Headers) != 0 {
		return "navigate_with_headers"
	}
	return "navigate"
}

// Kind returns "history".
func (History) Kind() string { return "history" }

// Kind returns "click".
func (Click) Kind() string { return "click" }

// Kind returns "hover".
func (Hover) Kind() string { return "hover" }

// Kind returns "fill".
func (Fill) Kind() string { return "fill" }

// Kind returns "type", or "insert_text" when Target is zero.
func (a Type) Kind() string {
	if a.Target.IsZero() {
		return "insert_text"
	}
	return "type"
}

// Kind returns "select".
func (Select) Kind() string { return "select" }

// Kind returns "select_option".
func (SelectOption) Kind() string { return "select_option" }

// Kind returns "select_text".
func (SelectText) Kind() string { return "select_text" }

// Kind returns "upload".
func (Upload) Kind() string { return "upload" }

// Kind returns "press_key".
func (PressKey) Kind() string { return "press_key" }

// Kind returns "submit".
func (Submit) Kind() string { return "submit" }

// Kind returns "focus".
func (Focus) Kind() string { return "focus" }

// Kind returns "scroll_into_view".
func (ScrollIntoView) Kind() string { return "scroll_into_view" }

// Kind returns "drag".
func (Drag) Kind() string { return "drag" }

func (Navigate) isAgentAction()       {}
func (History) isAgentAction()        {}
func (Click) isAgentAction()          {}
func (Hover) isAgentAction()          {}
func (Fill) isAgentAction()           {}
func (Type) isAgentAction()           {}
func (Select) isAgentAction()         {}
func (SelectOption) isAgentAction()   {}
func (SelectText) isAgentAction()     {}
func (Upload) isAgentAction()         {}
func (PressKey) isAgentAction()       {}
func (Submit) isAgentAction()         {}
func (Focus) isAgentAction()          {}
func (ScrollIntoView) isAgentAction() {}
func (Drag) isAgentAction()           {}
func (Navigate) isAction()            {}
func (History) isAction()             {}
func (Hover) isAction()               {}
func (Fill) isAction()                {}
func (Select) isAction()              {}
func (SelectOption) isAction()        {}
func (SelectText) isAction()          {}
func (Upload) isAction()              {}
func (Focus) isAction()               {}
func (ScrollIntoView) isAction()      {}

func actionFields(action AgentAction) map[string]any {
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
		if a.Mode != "" {
			fields["input_mode"] = a.Mode
		}
	case Type:
		fields["text"] = a.Text
		if !a.Target.IsZero() {
			fields["target"] = a.Target
			if a.Mode != "" {
				fields["input_mode"] = a.Mode
			}
		}
	case Select:
		fields["target"] = a.Target
		fields["values"] = nonNil(a.Values)
	case SelectOption:
		fields["target"] = a.Target
		fields["value"] = a.Value
	case SelectText:
		fields["target"] = a.Target
		fields["text"] = a.Text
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

// MarshalJSON encodes the Navigate with its "kind" for the wire.
func (a Navigate) MarshalJSON() ([]byte, error) {
	if a.URL == "" {
		return nil, invalidArgument("Navigate needs a URL")
	}
	if len(a.Headers) != 0 && a.Referrer != "" {
		return nil, invalidArgument("Navigate takes Headers or Referrer, not both; put the referrer in Headers as \"Referer\"")
	}
	return json.Marshal(actionFields(a))
}

// MarshalJSON encodes the History with its "kind" for the wire.
func (a History) MarshalJSON() ([]byte, error) { return json.Marshal(actionFields(a)) }

// MarshalJSON encodes the Click with its "kind" for the wire.
func (a Click) MarshalJSON() ([]byte, error) { return json.Marshal(actionFields(a)) }

// MarshalJSON encodes the Hover with its "kind" for the wire.
func (a Hover) MarshalJSON() ([]byte, error) { return json.Marshal(actionFields(a)) }

// MarshalJSON encodes the Fill with its "kind" for the wire.
func (a Fill) MarshalJSON() ([]byte, error) { return json.Marshal(actionFields(a)) }

// MarshalJSON encodes the Type with its "kind" for the wire.
func (a Type) MarshalJSON() ([]byte, error) { return json.Marshal(actionFields(a)) }

// MarshalJSON encodes the Select with its "kind" for the wire.
func (a Select) MarshalJSON() ([]byte, error) {
	if len(a.Values) == 0 {
		return nil, invalidArgument("Select needs at least one value")
	}
	return json.Marshal(actionFields(a))
}

// MarshalJSON encodes the SelectOption with its "kind" for the wire.
func (a SelectOption) MarshalJSON() ([]byte, error) { return json.Marshal(actionFields(a)) }

// MarshalJSON encodes the SelectText with its "kind" for the wire.
func (a SelectText) MarshalJSON() ([]byte, error) { return json.Marshal(actionFields(a)) }

// MarshalJSON encodes the Upload with its "kind" for the wire.
func (a Upload) MarshalJSON() ([]byte, error) { return json.Marshal(actionFields(a)) }

// MarshalJSON encodes the PressKey with its "kind" for the wire.
func (a PressKey) MarshalJSON() ([]byte, error) { return json.Marshal(actionFields(a)) }

// MarshalJSON encodes the Submit with its "kind" for the wire.
func (a Submit) MarshalJSON() ([]byte, error) { return json.Marshal(actionFields(a)) }

// MarshalJSON encodes the Focus with its "kind" for the wire.
func (a Focus) MarshalJSON() ([]byte, error) { return json.Marshal(actionFields(a)) }

// MarshalJSON encodes the ScrollIntoView with its "kind" for the wire.
func (a ScrollIntoView) MarshalJSON() ([]byte, error) { return json.Marshal(actionFields(a)) }

// MarshalJSON encodes the Drag with its "kind" for the wire.
func (a Drag) MarshalJSON() ([]byte, error) { return json.Marshal(actionFields(a)) }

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
	misuse      string
}

func (c *actionConfig) refuse(message string) {
	if c.misuse == "" {
		c.misuse = message
	}
}

type actionOption func(*actionConfig)

func (f actionOption) applyAction(c *actionConfig) { f(c) }

func (o ActionOptions) applyAction(c *actionConfig) {
	if o.Destination != "" {
		c.options.Destination = o.Destination
	}
	if o.Timeout < 0 {
		c.refuse("ActionOptions.Timeout must not be negative")
	}
	if o.Timeout > 0 {
		c.options.Timeout = o.Timeout
	}
	if o.MissingTarget < 0 {
		c.refuse("ActionOptions.MissingTarget must not be negative")
	}
	if o.MissingTarget > 0 {
		c.options.MissingTarget = o.MissingTarget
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

// Timeout sets the budget of an action or a wait. An action's budget covers
// locating the target through verification (default 30s); a wait's covers
// the whole wait (default 30s, 5m for RunScript's ScriptRunOptions). A sooner
// ctx deadline shortens the budget and never lengthens it. A duration <= 0
// fails with CodeInvalidParams before anything is sent.
func Timeout(timeout time.Duration) TimeoutOption {
	return TimeoutOption(timeout)
}

// TimeoutOption is the budget Timeout returns. It is both an ActionOption and
// a WaitOption.
type TimeoutOption time.Duration

func (t TimeoutOption) applyAction(c *actionConfig) {
	if t <= 0 {
		c.refuse(fmt.Sprintf("Timeout must be positive, got %s", time.Duration(t)))
		return
	}
	c.options.Timeout = time.Duration(t)
}

func (t TimeoutOption) applyWait(c *waitConfig) {
	if t <= 0 {
		c.misuse = fmt.Sprintf("Timeout must be positive, got %s", time.Duration(t))
		return
	}
	c.timeout = time.Duration(t)
}

// WaitOption configures a wait: WaitUntil, WaitForVisible, WaitForText,
// SolveTurnstile and Browser.WaitOperation. Timeout is the wait option.
type WaitOption interface {
	applyWait(*waitConfig)
}

type waitConfig struct {
	timeout time.Duration
	misuse  string
}

func waitBudget(ctx context.Context, options []WaitOption, fallback, limit time.Duration) (time.Duration, error) {
	config := waitConfig{timeout: fallback}
	for _, option := range options {
		if option != nil {
			option.applyWait(&config)
		}
	}
	if config.misuse != "" {
		return 0, invalidArgument("%s", config.misuse)
	}
	if config.timeout > limit {
		return 0, invalidArgument("Timeout must be at most %s, got %s", limit, config.timeout)
	}
	return serverWait(ctx, config.timeout), nil
}

// MissingTarget sets how long a target that matches nothing may stay missing
// before the action fails (default 5s, restarted by navigation). A duration
// <= 0 makes the action fail with CodeInvalidParams before anything is sent.
func MissingTarget(wait time.Duration) ActionOption {
	return actionOption(func(c *actionConfig) {
		if wait <= 0 {
			c.refuse(fmt.Sprintf("MissingTarget must be positive, got %s", wait))
			return
		}
		c.options.MissingTarget = wait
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
// Type use InputHuman, unless WithInputMode says otherwise. A stealth session
// already does both by default. On any other action it fails with
// CodeInvalidParams before anything is sent.
func Human() ActionOption {
	return actionOption(func(c *actionConfig) { c.human = true })
}

// WithInputMode sets how Fill and Type enter text. On any other action it fails
// with CodeInvalidParams before anything is sent.
func WithInputMode(mode InputMode) ActionOption {
	return actionOption(func(c *actionConfig) { c.mode = mode })
}

// WithOperationID sets the operation ID, so a caller can recover the action's
// record with Browser.Operation after a lost reply. IDs come from NewOperationID.
func WithOperationID(id string) ActionOption {
	return actionOption(func(c *actionConfig) { c.operationID = id })
}

func (c *actionConfig) shape(action AgentAction) AgentAction {
	switch action.(type) {
	case Click, Hover, Fill, Type, nil:
	default:
		if c.human {
			c.refuse("Human applies only to Click, Hover, Fill and Type, not " + action.Kind())
		}
	}
	switch action.(type) {
	case Fill, Type, nil:
	default:
		if c.mode != "" {
			c.refuse("WithInputMode applies only to Fill and Type, not " + action.Kind())
		}
	}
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
	return ""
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
	Action string `json:"action"`
	// Outcome says whether completion was proven.
	Outcome Outcome `json:"outcome"`
	// Dispatch says whether the input may have reached the page.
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
	// StartedAtMS is when the action started, in Unix milliseconds.
	StartedAtMS uint64 `json:"started_at_ms"`
	// FinishedAtMS is when the action finished, in Unix milliseconds.
	FinishedAtMS uint64 `json:"finished_at_ms"`
	// ElapsedMS is how long the action took, in milliseconds.
	ElapsedMS uint64 `json:"elapsed_ms"`
}

// Elapsed is how long the action took.
func (r Receipt) Elapsed() time.Duration {
	return time.Duration(r.ElapsedMS) * time.Millisecond
}

// StartedAt is when the action started.
func (r Receipt) StartedAt() time.Time {
	return time.UnixMilli(int64(r.StartedAtMS))
}
