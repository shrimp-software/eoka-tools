package eoka

import "encoding/json"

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

func (e *Expectation) Kind() string {
	if e == nil {
		return ""
	}
	kind, _ := e.fields["kind"].(string)
	return kind
}

func (e *Expectation) MarshalJSON() ([]byte, error) {
	if e == nil {
		return []byte("null"), nil
	}
	return json.Marshal(e.fields)
}

func (e *Expectation) UnmarshalJSON(data []byte) error {
	return json.Unmarshal(data, &e.fields)
}

func ExpectText(target, value string) *Expectation {
	return expectation("text", map[string]any{"target": target, "value": value})
}

func ExpectTextContains(target, value string) *Expectation {
	return expectation("text", map[string]any{"target": target, "value": value, "contains": true})
}

func ExpectURL(url string) *Expectation {
	return expectation("url", map[string]any{"value": url})
}

func ExpectURLContains(fragment string) *Expectation {
	return expectation("url", map[string]any{"value": fragment, "contains": true})
}

func ExpectValue(target, value string) *Expectation {
	return expectation("value", map[string]any{"target": target, "value": value})
}

func ExpectVisible(target string) *Expectation {
	return expectation("visible", map[string]any{"target": target})
}

func ExpectHidden(target string) *Expectation {
	return expectation("hidden", map[string]any{"target": target})
}

func ExpectFocused(target string) *Expectation {
	return expectation("focused", map[string]any{"target": target})
}

func ExpectEnabled(target string, enabled bool) *Expectation {
	return expectation("enabled", map[string]any{"target": target, "enabled": enabled})
}

func ExpectChecked(target string, checked bool) *Expectation {
	return expectation("checked", map[string]any{"target": target, "checked": checked})
}

func ExpectSelected(target string, values ...string) *Expectation {
	if values == nil {
		values = []string{}
	}
	return expectation("selected", map[string]any{"target": target, "values": values})
}

func ExpectDocumentReady() *Expectation {
	return expectation("document_ready", nil)
}

// ExpectNetworkIdle waits until the top document has loaded and no fetch or
// XHR request has been active for idleMs milliseconds.
func ExpectNetworkIdle(idleMs uint64) *Expectation {
	return expectation("network_idle", map[string]any{"idle_ms": idleMs})
}

func ExpectDownloadStarted() *Expectation {
	return expectation("download_started", nil)
}

func ExpectAll(conditions ...*Expectation) *Expectation {
	if conditions == nil {
		conditions = []*Expectation{}
	}
	return expectation("all", map[string]any{"conditions": conditions})
}
