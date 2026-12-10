package eoka

import (
	"context"
	"encoding/json"
	"errors"
	"testing"
	"time"
)

func TestEveryActionMethodSendsItsActionAndOptions(t *testing.T) {
	var sent struct {
		Action  map[string]any `json:"action"`
		Options map[string]any `json:"options"`
	}
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		sent.Action, sent.Options = nil, nil
		if err := json.Unmarshal(params, &sent); err != nil {
			t.Fatal(err)
		}
		return verifiedRecord(operationIDOf(params), "P1"), nil
	})
	ctx := context.Background()
	cases := []struct {
		name    string
		call    func() error
		kind    string
		field   string
		value   any
		options map[string]any
	}{
		{"Upload", func() error { return discard(page.Upload(ctx, CSS("#f"), []string{"/tmp/a.txt"})) }, "upload", "files", []any{"/tmp/a.txt"}, nil},
		{"Focus", func() error { return discard(page.Focus(ctx, Label("Name"))) }, "focus", "target", Label("Name"), nil},
		{"ScrollIntoView", func() error { return discard(page.ScrollIntoView(ctx, CSS("#end"))) }, "scroll_into_view", "target", CSS("#end"), nil},
		{"Back", func() error { return discard(page.Back(ctx)) }, "history", "delta", float64(-1), nil},
		{"Forward", func() error { return discard(page.Forward(ctx)) }, "history", "delta", float64(1), nil},
		{"Reload", func() error { return discard(page.Reload(ctx)) }, "history", "delta", float64(0), nil},
		{"MissingTarget", func() error { return discard(page.Hover(ctx, CSS("#a"), MissingTarget(2*time.Second))) }, "hover", "", nil, map[string]any{"missing_target_ms": float64(2000)}},
		{"InNewTab", func() error { return discard(page.Click(ctx, CSS("#a"), ExpectURLContains("/b"), InNewTab())) }, "click", "", nil, map[string]any{"destination": "new_tab"}},
		{"InCurrentOrNewTab", func() error {
			return discard(page.Click(ctx, CSS("#a"), ExpectURLContains("/b"), InCurrentOrNewTab()))
		}, "click", "", nil, map[string]any{"destination": "current_or_new"}},
		{"NoWaitForTarget", func() error { return discard(page.Hover(ctx, CSS("#a"), NoWaitForTarget())) }, "hover", "", nil, map[string]any{"wait_for_target": false}},
		{"SelectOption", func() error { return discard(page.Do(ctx, SelectOption{Target: CSS("#s"), Value: "b"})) }, "select_option", "value", "b", nil},
	}
	for _, c := range cases {
		if err := c.call(); err != nil {
			t.Fatalf("%s: %v", c.name, err)
		}
		if sent.Action["kind"] != c.kind {
			t.Fatalf("%s sent action %#v", c.name, sent.Action)
		}
		if c.field != "" {
			got, _ := json.Marshal(sent.Action[c.field])
			want, _ := json.Marshal(c.value)
			if string(got) != string(want) {
				t.Fatalf("%s sent %s=%s, want %s", c.name, c.field, got, want)
			}
		}
		for key, value := range c.options {
			if sent.Options[key] != value {
				t.Fatalf("%s sent options %#v, want %s=%v", c.name, sent.Options, key, value)
			}
		}
	}
}

func TestEvaluateRawSendsRawJSON(t *testing.T) {
	var sent map[string]any
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		if method != "eval" {
			return nil, &rpcError{Code: ClassUnknownMethod, Message: method}
		}
		_ = json.Unmarshal(params, &sent)
		return map[string]any{"a": 1}, nil
	})
	raw, err := page.EvaluateRaw(context.Background(), "({a: 1})")
	if err != nil || string(raw) != `{"a":1}` || sent["code"] != "({a: 1})" || sent["raw"] != true || sent["json"] != true {
		t.Fatalf("%s %#v %v", raw, sent, err)
	}
}

func TestRecordingCancelDiscardsTheVideo(t *testing.T) {
	var cancelled string
	b := newFakeBrowser(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		var request map[string]any
		_ = json.Unmarshal(params, &request)
		switch method {
		case "recording.start":
			return map[string]any{"recordingId": request["recordingId"], "pageId": "P1", "path": request["path"], "state": "running"}, nil
		case "recording.cancel":
			cancelled, _ = request["recordingId"].(string)
			return map[string]any{"recordingId": cancelled, "pageId": "P1", "path": "/tmp/a.mp4", "state": "cancelled"}, nil
		}
		return nil, &rpcError{Code: ClassUnknownMethod, Message: method}
	})
	recording, err := b.Page("P1").Record(context.Background(), "a.mp4", RecordOptions{})
	if err != nil {
		t.Fatal(err)
	}
	record, err := recording.Cancel(context.Background())
	if err != nil || record.State != RecordingCancelled || cancelled != recording.ID() {
		t.Fatalf("%#v %v", record, err)
	}
}

func TestWithDefaultTimeoutSetsTheCallDefault(t *testing.T) {
	var launch, connect options
	WithDefaultTimeout(5 * time.Second).applyConnect(&connect)
	WithDefaultTimeout(6 * time.Second).applyLaunch(&launch)
	if connect.defaultTimeout != 5*time.Second || launch.defaultTimeout != 6*time.Second {
		t.Fatalf("defaults %s %s", connect.defaultTimeout, launch.defaultTimeout)
	}
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		time.Sleep(time.Second)
		return "late", nil
	})
	page.b.t.defaultTimeout = 50 * time.Millisecond
	if _, err := page.Text(context.Background()); !errors.Is(err, context.DeadlineExceeded) {
		t.Fatalf("a call past WithDefaultTimeout: %v", err)
	}
}

func TestCodeHintNamesTheNextStep(t *testing.T) {
	if CodePreconditionFailed.Hint() == "" || Code("not_a_code").Hint() != "" {
		t.Fatalf("hints: %q %q", CodePreconditionFailed.Hint(), Code("not_a_code").Hint())
	}
}

func TestLocatorFormatRoundTripsOrRefuses(t *testing.T) {
	for _, l := range []Locator{CSS("#a"), Text("Go").Exact(), Label("Email"), Placeholder("Find"), Role("button").Named("Save"), ID("q")} {
		line, err := l.Format()
		if err != nil {
			t.Fatalf("%v: %v", l, err)
		}
		back, err := ParseLocator(line)
		if err != nil || back.String() != line {
			t.Fatalf("%s did not round-trip: %v %v", line, back, err)
		}
	}
	for _, l := range []Locator{{}, CSS("#a").Nth(1), CSS("#a").InFrame("F1"), CSS("#a").Exact()} {
		if _, err := l.Format(); !errors.Is(err, CodeInvalidParams) {
			t.Fatalf("%v formatted: %v", l, err)
		}
	}
}

func TestWithDefaultTimeoutRefusesNonPositive(t *testing.T) {
	for _, d := range []time.Duration{0, -time.Second} {
		if _, err := Launch(context.Background(), WithDefaultTimeout(d), WithServerPath("/nonexistent")); !errors.Is(err, CodeInvalidParams) || !NotSent(err) {
			t.Fatalf("WithDefaultTimeout(%s): %v", d, err)
		}
	}
	var o options
	o.defaultTimeout = time.Minute
	WithoutDefaultTimeout().applyConnect(&o)
	if o.defaultTimeout != 0 || o.invalid != nil {
		t.Fatalf("WithoutDefaultTimeout: %#v", o)
	}
}

func TestBrowserRecordingReattachesByID(t *testing.T) {
	b := newFakeBrowser(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		var request map[string]any
		_ = json.Unmarshal(params, &request)
		return map[string]any{"recordingId": request["recordingId"], "pageId": "P1", "path": "/tmp/a.mp4", "state": "running"}, nil
	})
	record, err := b.Recording("rec-1").Status(context.Background())
	if err != nil || record.RecordingID != "rec-1" || record.State != RecordingRunning {
		t.Fatalf("%#v %v", record, err)
	}
}

func TestOperationAndReceiptTimes(t *testing.T) {
	finished := uint64(1_700_000_000_250)
	record := OperationRecord{StartedAtMS: 1_700_000_000_000, FinishedAtMS: &finished, Receipt: &Receipt{StartedAtMS: 1_700_000_000_010, ElapsedMS: 190}}
	end, done := record.FinishedAt()
	if !record.StartedAt().Equal(time.UnixMilli(1_700_000_000_000)) || !done || end.Sub(record.StartedAt()) != 250*time.Millisecond || !record.Receipt.StartedAt().Equal(time.UnixMilli(1_700_000_000_010)) || record.Receipt.Elapsed() != 190*time.Millisecond {
		t.Fatalf("%v %v %v", record.StartedAt(), end, record.Receipt.StartedAt())
	}
	if _, done := (OperationRecord{}).FinishedAt(); done {
		t.Fatal("an unfinished operation must report no FinishedAt")
	}
}

func TestErrorClassAndCodeAreErrors(t *testing.T) {
	if ClassTimeout.Error() != "eoka: Timeout" || CodeInvalidParams.Error() == "" {
		t.Fatalf("ErrorClass.Error() = %q", ClassTimeout.Error())
	}
	if (SelectOption{}).Kind() != "select_option" {
		t.Fatal("SelectOption kind")
	}
}
