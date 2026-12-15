package eoka

import "encoding/json"

// Expectation is an observable condition that proves an action worked. Build one
// with the Expect* functions.
type Expectation struct {
	fields map[string]any
}

func expectation(kind string, fields map[string]any) *Expectation {
	if fields == nil {
		fields = map[string]any{}
	}
	fields["kind"] = kind
	return &Expectation{fields: fields}
}

// Kind returns the expectation's kind, such as "text", or "" for nil.
func (e *Expectation) Kind() string {
	if e == nil {
		return ""
	}
	kind, _ := e.fields["kind"].(string)
	return kind
}

// MarshalJSON encodes the expectation in the wire form; nil encodes as null.
func (e *Expectation) MarshalJSON() ([]byte, error) {
	if e == nil {
		return []byte("null"), nil
	}
	return json.Marshal(e.fields)
}

// UnmarshalJSON reads an expectation in the wire form.
func (e *Expectation) UnmarshalJSON(data []byte) error {
	return json.Unmarshal(data, &e.fields)
}

// ExpectText holds when target's text equals value.
func ExpectText(target Locator, value string) *Expectation {
	return expectation("text", map[string]any{"target": target, "value": value})
}

// ExpectTextContains holds when target's text contains value.
func ExpectTextContains(target Locator, value string) *Expectation {
	return expectation("text", map[string]any{"target": target, "value": value, "contains": true})
}

// ExpectURL holds when the page URL equals url.
func ExpectURL(url string) *Expectation {
	return expectation("url", map[string]any{"value": url})
}

// ExpectURLContains holds when the page URL contains fragment.
func ExpectURLContains(fragment string) *Expectation {
	return expectation("url", map[string]any{"value": fragment, "contains": true})
}

// ExpectValue holds when target's value equals value.
func ExpectValue(target Locator, value string) *Expectation {
	return expectation("value", map[string]any{"target": target, "value": value})
}

// ExpectVisible holds when target is visible.
func ExpectVisible(target Locator) *Expectation {
	return expectation("visible", map[string]any{"target": target})
}

// ExpectHidden holds when target is hidden or absent.
func ExpectHidden(target Locator) *Expectation {
	return expectation("hidden", map[string]any{"target": target})
}

// ExpectFocused holds when target has focus.
func ExpectFocused(target Locator) *Expectation {
	return expectation("focused", map[string]any{"target": target})
}

// ExpectEnabled holds when target's enabled state equals enabled.
func ExpectEnabled(target Locator, enabled bool) *Expectation {
	return expectation("enabled", map[string]any{"target": target, "enabled": enabled})
}

// ExpectChecked holds when target's checked state equals checked.
func ExpectChecked(target Locator, checked bool) *Expectation {
	return expectation("checked", map[string]any{"target": target, "checked": checked})
}

// ExpectSelected holds when exactly values are selected in target.
func ExpectSelected(target Locator, values ...string) *Expectation {
	if values == nil {
		values = []string{}
	}
	return expectation("selected", map[string]any{"target": target, "values": values})
}

// ExpectDocumentReady holds when the document is interactive or complete.
func ExpectDocumentReady() *Expectation {
	return expectation("document_ready", nil)
}

// ExpectNetworkIdle waits until the top document has loaded and no fetch or
// XHR request has been active for idleMs milliseconds.
func ExpectNetworkIdle(idleMs uint64) *Expectation {
	return expectation("network_idle", map[string]any{"idle_ms": idleMs})
}

// ExpectDownloadStarted holds when the action started a download.
func ExpectDownloadStarted() *Expectation {
	return expectation("download_started", nil)
}

// ExpectAll holds when every condition holds in the same observation.
func ExpectAll(conditions ...*Expectation) *Expectation {
	if conditions == nil {
		conditions = []*Expectation{}
	}
	return expectation("all", map[string]any{"conditions": conditions})
}
