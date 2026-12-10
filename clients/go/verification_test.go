package eoka

import (
	"context"
	"encoding/json"
	"errors"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"
)

func operationIDOf(params json.RawMessage) string {
	var request struct {
		OperationID string `json:"operation_id"`
	}
	_ = json.Unmarshal(params, &request)
	return request.OperationID
}

func TestConvenienceActionsRequireCompleteVerifiedEvidence(t *testing.T) {
	cases := []struct {
		name   string
		record func(id string) map[string]any
		code   Code
	}{
		{"receipt not verified", func(id string) map[string]any {
			record := verifiedRecord(id, "P1")
			record["receipt"] = map[string]any{"outcome": "outcome_unknown", "target_id": "P1"}
			return record
		}, "verified_complete"},
		{"receipt missing", func(id string) map[string]any {
			record := verifiedRecord(id, "P1")
			delete(record, "receipt")
			return record
		}, "verified_complete"},
		{"error code present", func(id string) map[string]any {
			record := verifiedRecord(id, "P1")
			record["error_code"] = "cleanup_failed"
			return record
		}, "cleanup_failed"},
		{"cancelled state", func(id string) map[string]any {
			record := verifiedRecord(id, "P1")
			record["state"] = "cancelled"
			return record
		}, "verified_complete"},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
				return c.record(operationIDOf(params)), nil
			})
			_, err := page.Fill(callContext(t), CSS("#name"), "value")
			var operationErr *OperationError
			if !errors.As(err, &operationErr) || !operationErr.Uncertain || !errors.Is(err, c.code) {
				t.Fatalf("unverified record accepted or misreported: %v", err)
			}
		})
	}
}

func TestActionsWithoutExpectationFailBeforeDispatch(t *testing.T) {
	var dispatched atomic.Int32
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		dispatched.Add(1)
		return verifiedRecord(operationIDOf(params), "P1"), nil
	})
	ctx := callContext(t)
	calls := map[string]func() error{
		"Click":       func() error { return discard(page.Click(ctx, CSS("#go"), nil)) },
		"Click text":  func() error { return discard(page.Click(ctx, Text("Go"), nil)) },
		"Click human": func() error { return discard(page.Click(ctx, CSS("#go"), nil, Human())) },
		"DoubleClick": func() error { return discard(page.DoubleClick(ctx, CSS("#go"), nil)) },
		"Type":        func() error { return discard(page.Type(ctx, CSS("#user"), "bob", nil)) },
		"Type bulk":   func() error { return discard(page.Type(ctx, CSS("#user"), "bob", nil, WithInputMode(InputBulk))) },
		"Submit":      func() error { return discard(page.Submit(ctx, CSS("form"), nil)) },
		"Drag":        func() error { return discard(page.Drag(ctx, CSS("#a"), 1, 1, nil)) },
		"PressKey":    func() error { return discard(page.PressKey(ctx, "Enter", nil)) },
	}
	for _, action := range []Action{Submit{Target: CSS("form")}.Expecting(nil), Drag{Target: CSS("#a")}.Expecting(nil), Type{Text: "x"}.Expecting(nil)} {
		calls["Perform "+action.Kind()] = func() error {
			_, err := page.Perform(ctx, action)
			return err
		}
	}
	for name, call := range calls {
		err := call()
		var operationErr *OperationError
		if !errors.Is(err, CodeExpectationRequired) || !errors.As(err, &operationErr) || operationErr.Uncertain || len(operationErr.OperationID) != 36 {
			t.Fatalf("%s: %v", name, err)
		}
	}
	for name, call := range map[string]func() error{
		"empty Expect option": func() error { return discard(page.Click(ctx, CSS("#go"), nil, ActionOptions{Expect: &Expectation{}})) },
		"Expect option":       func() error { return discard(page.Click(ctx, CSS("#go"), nil, Expect(expectSaved))) },
		"both":                func() error { return discard(page.Click(ctx, CSS("#go"), expectSaved, Expect(expectSaved))) },
	} {
		if err := call(); !errors.Is(err, CodeInvalidParams) || !NotSent(err) {
			t.Fatalf("%s: %v", name, err)
		}
	}
	if dispatched.Load() != 0 {
		t.Fatalf("%d actions without an expectation reached the server", dispatched.Load())
	}
	for name, call := range map[string]func() error{
		"Goto":  func() error { return discard(page.Goto(ctx, "https://example.com")) },
		"Fill":  func() error { return discard(page.Fill(ctx, CSS("#user"), "bob")) },
		"Hover": func() error { return discard(page.Hover(ctx, CSS("#go"))) },
	} {
		if err := call(); err != nil {
			t.Fatalf("%s needs no expectation: %v", name, err)
		}
	}
}

func TestPerformGeneratesAnOperationIDWhenEmpty(t *testing.T) {
	var sent string
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		sent = operationIDOf(params)
		return verifiedRecord(sent, "P1"), nil
	})
	record, err := page.Perform(callContext(t), Hover{Target: CSS("#go")})
	if err != nil || len(sent) != 36 || record.ID != sent {
		t.Fatalf("Perform did not generate an operation ID: %q %+v %v", sent, record, err)
	}
}

func TestActionInputModesMatchTheirMethods(t *testing.T) {
	modes := make(chan string, 8)
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		var request struct {
			Action map[string]any `json:"action"`
		}
		_ = json.Unmarshal(params, &request)
		modes <- request.Action["input_mode"].(string)
		return verifiedRecord(operationIDOf(params), "P1"), nil
	})
	ctx := callContext(t)
	want := []string{"sequential", "human", "sequential", "sequential", "sequential", "bulk"}
	calls := []func() error{
		func() error { return discard(page.Fill(ctx, CSS("#a"), "v")) },
		func() error { return discard(page.Fill(ctx, CSS("#a"), "v", Human())) },
		func() error { return discard(page.Type(ctx, CSS("#a"), "v", expectSaved)) },
		func() error { return discard(page.Fill(ctx, CSS("#a"), "v", WithInputMode(""))) },
		func() error { return discard(page.Type(ctx, CSS("#a"), "v", expectSaved, WithInputMode(""))) },
		func() error { return discard(page.Fill(ctx, CSS("#a"), "v", WithInputMode(InputBulk))) },
	}
	for i, call := range calls {
		if err := call(); err != nil {
			t.Fatal(err)
		}
		if got := <-modes; got != want[i] {
			t.Fatalf("call %d sent input_mode %q, want %q", i, got, want[i])
		}
	}
}

func TestConvenienceActionBudget(t *testing.T) {
	timeouts := make(chan float64, 4)
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		var request struct {
			Options struct {
				TimeoutMS float64 `json:"timeout_ms"`
			} `json:"options"`
		}
		_ = json.Unmarshal(params, &request)
		timeouts <- request.Options.TimeoutMS
		return verifiedRecord(operationIDOf(params), "P1"), nil
	})
	if _, err := page.Hover(context.Background(), CSS("#a")); err != nil || <-timeouts != 30000 {
		t.Fatalf("unbounded action must send the 30s default: %v", err)
	}
	if _, err := page.Hover(context.Background(), CSS("#a"), ActionOptions{Timeout: 1234 * time.Millisecond}); err != nil || <-timeouts != 1234 {
		t.Fatalf("explicit action timeout must be sent unchanged: %v", err)
	}
	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Second)
	defer cancel()
	if _, err := page.Hover(ctx, CSS("#a")); err != nil {
		t.Fatal(err)
	}
	if got := <-timeouts; got < 9000 || got > 10000 {
		t.Fatalf("a 20s context must leave the server a 10s action budget, got %vms", got)
	}
	if _, err := page.Hover(ctx, CSS("#a"), ActionOptions{Timeout: time.Minute}); err != nil {
		t.Fatal(err)
	}
	if got := <-timeouts; got < 9000 || got > 10000 {
		t.Fatalf("an explicit timeout past the context must be clamped to it, got %vms", got)
	}
}

func TestCancelledContextCancelsTheRunningAction(t *testing.T) {
	cancelled := make(chan string, 1)
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		return nil, &rpcError{Code: ClassUnknownMethod, Message: method}
	})
	ctx, cancel := context.WithCancel(context.Background())
	page.b = newFakeBrowser(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		record := verifiedRecord("op", "P1")
		record["state"], record["outcome"], record["receipt"] = "running", "outcome_unknown", nil
		switch method {
		case "actions.perform":
			record["id"] = operationIDOf(params)
			cancel()
		case "operations.cancel":
			var request struct {
				ID string `json:"id"`
			}
			_ = json.Unmarshal(params, &request)
			cancelled <- request.ID
		}
		return record, nil
	})
	_, err := page.Hover(ctx, CSS("#a"), WithOperationID("op-cancel"))
	if !errors.Is(err, context.Canceled) {
		t.Fatalf("cancelled action = %v", err)
	}
	select {
	case id := <-cancelled:
		if id != "op-cancel" {
			t.Fatalf("cancelled %q", id)
		}
	case <-time.After(3 * time.Second):
		t.Fatal("a cancelled context must cancel the running operation")
	}
}

func TestRunningActionStopsAtItsDeadlineAsUncertain(t *testing.T) {
	var waits atomic.Int32
	var largestWait atomic.Int64
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		return nil, &rpcError{Code: ClassUnknownMethod, Message: method}
	})
	page.b = newFakeBrowser(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		record := verifiedRecord("op", "P1")
		record["state"], record["outcome"], record["receipt"] = "running", "outcome_unknown", nil
		switch method {
		case "actions.perform":
			record["id"] = operationIDOf(params)
		case "operations.wait":
			var request struct {
				ID        string `json:"id"`
				TimeoutMS int64  `json:"timeout_ms"`
			}
			_ = json.Unmarshal(params, &request)
			waits.Add(1)
			if request.TimeoutMS > largestWait.Load() {
				largestWait.Store(request.TimeoutMS)
			}
			record["id"] = request.ID
		}
		return record, nil
	})
	ctx, cancel := context.WithTimeout(context.Background(), 400*time.Millisecond)
	defer cancel()
	_, err := page.Hover(ctx, CSS("#a"))
	var operationErr *OperationError
	if !errors.As(err, &operationErr) || !operationErr.Uncertain || operationErr.Record.State != "running" || !errors.Is(err, CodeOperationRunning) {
		t.Fatalf("running action = %v", err)
	}
	if waits.Load() == 0 || largestWait.Load() > 300 {
		t.Fatalf("waits must stay inside the deadline less a settle margin: %d waits, largest %dms", waits.Load(), largestWait.Load())
	}
}

func TestNewPageClosesTheTabWhenNavigationFails(t *testing.T) {
	for _, cleanupFails := range []bool{false, true} {
		var closed atomic.Int32
		b := newFakeBrowser(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
			switch method {
			case "browser.new_page":
				return map[string]any{"pageId": "PAGE1"}, nil
			case "actions.perform":
				record := verifiedRecord(operationIDOf(params), "PAGE1")
				record["outcome"], record["error_code"] = "outcome_unknown", "action_timeout"
				record["receipt"] = map[string]any{"outcome": "outcome_unknown", "target_id": "PAGE1"}
				return record, nil
			case "browser.close_tab":
				closed.Add(1)
				if cleanupFails {
					return nil, &rpcError{Code: ClassInternal, Message: "close failed"}
				}
				return map[string]any{}, nil
			}
			return nil, &rpcError{Code: ClassUnknownMethod, Message: method}
		})
		page, err := b.NewPage(callContext(t), "https://slow.example")
		if page != nil || !errors.Is(err, CodeActionTimeout) || closed.Load() != 1 {
			t.Fatalf("cleanupFails=%v: page=%v err=%v closes=%d", cleanupFails, page, err, closed.Load())
		}
		if cleanupFails != strings.Contains(err.Error(), "close failed") {
			t.Fatalf("cleanupFails=%v: cleanup failure reporting = %v", cleanupFails, err)
		}
	}
}

func TestAbandonedNewPageClosesTheLateTab(t *testing.T) {
	for _, cleanupFails := range []bool{false, true} {
		release := make(chan struct{})
		closedTab := make(chan string, 1)
		var once sync.Once
		b := newFakeBrowser(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
			switch method {
			case "browser.new_page":
				<-release
				return map[string]any{"pageId": "LATE"}, nil
			case "browser.close_tab":
				var request struct {
					PageID string `json:"pageId"`
				}
				_ = json.Unmarshal(params, &request)
				closedTab <- request.PageID
				if cleanupFails {
					return nil, &rpcError{Code: ClassInternal, Message: "close failed"}
				}
				return map[string]any{}, nil
			}
			return nil, &rpcError{Code: ClassUnknownMethod, Message: method}
		})
		ctx, cancel := context.WithCancel(callContext(t))
		done := make(chan error, 1)
		go func() {
			_, err := b.NewPage(ctx, "")
			done <- err
		}()
		time.Sleep(20 * time.Millisecond)
		cancel()
		if err := <-done; !errors.Is(err, context.Canceled) {
			t.Fatalf("abandoned NewPage = %v", err)
		}
		once.Do(func() { close(release) })
		if got := <-closedTab; got != "LATE" {
			t.Fatalf("closed %q, want the late tab", got)
		}
		err := b.Close(callContext(t))
		if cleanupFails != (err != nil && strings.Contains(err.Error(), "close failed")) {
			t.Fatalf("cleanupFails=%v: Close = %v", cleanupFails, err)
		}
	}
}

func TestWaitsTakeTheirTimeoutAndCtxOnlyShortensIt(t *testing.T) {
	timeouts := make(chan float64, 4)
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		var request struct {
			Timeout float64 `json:"timeout"`
		}
		_ = json.Unmarshal(params, &request)
		timeouts <- request.Timeout
		return map[string]any{}, nil
	})
	ctx := context.Background()
	for _, call := range []func() error{
		func() error { return page.WaitFor(ctx, "#a") },
		func() error { return page.WaitForVisible(ctx, Text("a")) },
		func() error { return page.WaitForText(ctx, "a") },
	} {
		if err := call(); err != nil || <-timeouts != 30000 {
			t.Fatalf("wait without a ctx deadline must send 30000: %v", err)
		}
	}
	bounded, cancel := context.WithTimeout(ctx, 60*time.Second)
	defer cancel()
	if err := page.WaitFor(bounded, "#a"); err != nil {
		t.Fatal(err)
	} else if got := <-timeouts; got != 30000 {
		t.Fatalf("wait under a 60s ctx sent %v, want the 30s default", got)
	}
	if err := page.WaitUntil(bounded, ExpectVisible(CSS("#a")), Timeout(2*time.Minute)); err != nil {
		t.Fatal(err)
	} else if got := <-timeouts; got < 58000 || got > 59000 {
		t.Fatalf("Timeout(2m) under a 60s ctx sent %v, want about 59000", got)
	}
	if err := page.WaitForText(ctx, "a", Timeout(90*time.Second)); err != nil || <-timeouts != 90000 {
		t.Fatalf("Timeout(90s) without a ctx deadline: %v", err)
	}
	if err := page.WaitFor(ctx, "#a", Timeout(0)); !errors.Is(err, CodeInvalidParams) {
		t.Fatalf("Timeout(0) on a wait: %v", err)
	}
	short, stop := context.WithTimeout(ctx, 2*time.Second)
	defer stop()
	if err := page.WaitFor(short, "#a"); err != nil {
		t.Fatal(err)
	} else if got := <-timeouts; got < 1700 || got > 1800 {
		t.Fatalf("wait under a 2s ctx sent %v, want about 1800", got)
	}
}

func TestCallsWithoutADeadlineUseTheDefault(t *testing.T) {
	release := make(chan struct{})
	t.Cleanup(func() { close(release) })
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		<-release
		return "late", nil
	})
	page.b.t.defaultTimeout = 50 * time.Millisecond
	started := time.Now()
	_, err := page.Text(context.Background())
	if !errors.Is(err, context.DeadlineExceeded) || !strings.Contains(err.Error(), "text exceeded its 50ms deadline") || time.Since(started) > 5*time.Second {
		t.Fatalf("default deadline = %v after %s", err, time.Since(started))
	}
	ctx, cancel := context.WithTimeout(context.Background(), 150*time.Millisecond)
	defer cancel()
	started = time.Now()
	if _, err := page.Text(ctx); !errors.Is(err, context.DeadlineExceeded) || time.Since(started) < 140*time.Millisecond {
		t.Fatalf("caller deadline must replace the default: %v after %s", err, time.Since(started))
	}
}

func TestDefaultDeadlineCoversRequestedServerWaits(t *testing.T) {
	cases := []struct {
		method string
		params any
		want   time.Duration
	}{
		{"text", map[string]any{"pageId": "P1"}, 0},
		{"wait", map[string]any{"timeout": int64(200000)}, 200 * time.Second},
		{"actions.perform", map[string]any{"options": ActionOptions{Timeout: 300 * time.Second}}, 300 * time.Second},
		{"actions.perform", map[string]any{"options": ActionOptions{}}, 30 * time.Second},
		{"agent.step", map[string]any{"action_timeout_ms": float64(1000), "timeout_ms": uint64(2000)}, 3 * time.Second},
		{"browser.launch", map[string]any{"autoSolveCloudflare": map[string]any{"timeoutMs": int64(5000)}}, 5 * time.Second},
		{"operations.wait", map[string]any{"timeout_ms": uint64(1 << 62)}, maxOperationWait},
		{"script.run", map[string]any{"yaml": "x"}, 300 * time.Second},
		{"agent.observe", map[string]any{}, 3 * time.Second},
	}
	for _, c := range cases {
		if got := requestedServerWait(c.method, c.params); got != c.want {
			t.Fatalf("requestedServerWait(%s, %v) = %s, want %s", c.method, c.params, got, c.want)
		}
	}
}

func TestMisusedActionOptionsFailBeforeDispatch(t *testing.T) {
	var sent atomic.Int32
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		sent.Add(1)
		return verifiedRecord(operationIDOf(params), "P1"), nil
	})
	ctx := callContext(t)
	calls := map[string]func() error{
		"Timeout zero":             func() error { return discard(page.Fill(ctx, CSS("#a"), "x", Timeout(0))) },
		"Timeout negative":         func() error { return discard(page.Fill(ctx, CSS("#a"), "x", Timeout(-time.Second))) },
		"MissingTarget zero":       func() error { return discard(page.Hover(ctx, CSS("#a"), MissingTarget(0))) },
		"options negative timeout": func() error { return discard(page.Hover(ctx, CSS("#a"), ActionOptions{Timeout: -1})) },
		"options negative missing": func() error { return discard(page.Hover(ctx, CSS("#a"), ActionOptions{MissingTarget: -1})) },
		"Human on Select":          func() error { return discard(page.Select(ctx, CSS("#s"), "a", Human())) },
		"Human on Goto":            func() error { return discard(page.Goto(ctx, "https://example.com", Human())) },
		"input mode on Click": func() error {
			return discard(page.Click(ctx, CSS("#a"), ExpectVisible(CSS("#b")), WithInputMode(InputBulk)))
		},
		"input mode on Perform": func() error {
			_, err := page.Perform(ctx, Focus{Target: CSS("#a")}, WithInputMode(InputHuman))
			return err
		},
	}
	for name, call := range calls {
		err := call()
		var operationErr *OperationError
		if !errors.Is(err, CodeInvalidParams) || !errors.As(err, &operationErr) || operationErr.Uncertain {
			t.Fatalf("%s: %v", name, err)
		}
	}
	if _, err := page.b.NewPage(ctx, "https://example.com", Human()); !errors.Is(err, CodeInvalidParams) {
		t.Fatalf("NewPage with Human: %v", err)
	}
	if sent.Load() != 0 {
		t.Fatalf("%d misused calls reached the server", sent.Load())
	}
	for name, call := range map[string]func() error{
		"Human click": func() error { return discard(page.Click(ctx, CSS("#a"), ExpectVisible(CSS("#b")), Human())) },
		"Human fill":  func() error { return discard(page.Fill(ctx, CSS("#a"), "x", Human())) },
		"Bulk type": func() error {
			return discard(page.Type(ctx, CSS("#a"), "x", ExpectVisible(CSS("#b")), WithInputMode(InputBulk)))
		},
		"zero options":  func() error { return discard(page.Hover(ctx, CSS("#a"), ActionOptions{})) },
		"short timeout": func() error { return discard(page.Hover(ctx, CSS("#a"), Timeout(time.Millisecond))) },
	} {
		if err := call(); err != nil {
			t.Fatalf("%s: %v", name, err)
		}
	}
}

func TestCancelledContextCancelsPerformAndAgentStepInFlight(t *testing.T) {
	for _, method := range []string{"actions.perform", "agent.step"} {
		cancelled := make(chan string, 1)
		ctx, cancel := context.WithCancel(context.Background())
		b := newFakeBrowser(t, func(id int64, called string, params json.RawMessage) (any, *rpcError) {
			switch called {
			case method:
				cancel()
				time.Sleep(200 * time.Millisecond)
				return nil, &rpcError{Code: ClassTimeout, Message: "late"}
			case "operations.cancel":
				var request struct {
					ID string `json:"id"`
				}
				_ = json.Unmarshal(params, &request)
				cancelled <- request.ID
				return verifiedRecord(request.ID, "P1"), nil
			}
			return nil, &rpcError{Code: ClassUnknownMethod, Message: called}
		})
		page := b.Page("P1")
		var err error
		if method == "actions.perform" {
			_, err = page.Perform(ctx, Hover{Target: CSS("#a")}, WithOperationID("op-in-flight"))
		} else {
			_, err = page.AgentStep(ctx, AgentStepRequest{OperationID: "op-in-flight", Action: Hover{Target: CSS("#a")}})
		}
		if !errors.Is(err, context.Canceled) || NotSent(err) {
			t.Fatalf("%s: cancelled call = %v", method, err)
		}
		select {
		case id := <-cancelled:
			if id != "op-in-flight" {
				t.Fatalf("%s cancelled %q", method, id)
			}
		case <-time.After(3 * time.Second):
			t.Fatalf("%s: a cancelled context must cancel the operation it started", method)
		}
	}
}

func TestLocalRefusalsAreNotSent(t *testing.T) {
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		t.Errorf("%s was sent", method)
		return nil, &rpcError{Code: ClassUnknownMethod, Message: method}
	})
	ctx := context.Background()
	_, clickErr := page.Click(ctx, CSS("#a"), nil)
	_, doErr := page.Do(ctx, Click{Target: CSS("#a")}.Expecting(nil))
	_, stepErr := page.AgentStep(ctx, AgentStepRequest{Action: Hover{Target: CSS("#a")}, ActionTimeout: -time.Second})
	for name, err := range map[string]error{"click": clickErr, "do": doErr} {
		if !NotSent(err) || !errors.Is(err, CodeExpectationRequired) {
			t.Fatalf("%s: %v (NotSent %v)", name, err, NotSent(err))
		}
	}
	if !NotSent(stepErr) || !errors.Is(stepErr, CodeInvalidParams) {
		t.Fatalf("negative ActionTimeout: %v", stepErr)
	}
}
