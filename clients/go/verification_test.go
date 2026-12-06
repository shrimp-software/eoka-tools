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
		code   string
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
		{"another page", func(id string) map[string]any {
			return verifiedRecord(id, "P2")
		}, ErrCodeProtocol},
		{"receipt for another page", func(id string) map[string]any {
			record := verifiedRecord(id, "P1")
			record["receipt"] = map[string]any{"outcome": "verified_complete", "target_id": "P2"}
			return record
		}, ErrCodeProtocol},
		{"another operation", func(id string) map[string]any {
			return verifiedRecord("other", "P1")
		}, ErrCodeProtocol},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
				return c.record(operationIDOf(params)), nil
			})
			err := page.Fill(callContext(t), "#name", "value")
			var operationErr *OperationError
			if !errors.As(err, &operationErr) || !operationErr.Uncertain || !HasCode(err, c.code) {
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
		"Click":          func() error { return page.Click(ctx, "#go") },
		"ClickText":      func() error { return page.ClickText(ctx, "Go") },
		"HumanClick":     func() error { return page.HumanClick(ctx, "#go") },
		"HumanClickText": func() error { return page.HumanClickText(ctx, "Go") },
		"TypeInto":       func() error { return page.TypeInto(ctx, "#user", "bob") },
		"TypeWithMode":   func() error { return page.TypeWithMode(ctx, "#user", "bob", "bulk") },
		"PressKey":       func() error { return page.PressKey(ctx, "Enter") },
		"empty Expect":   func() error { return page.Click(ctx, "#go", ActionOptions{Expect: map[string]any{}}) },
	}
	for _, kind := range []string{"submit", "drag", "insert_text"} {
		calls["Perform "+kind] = func() error {
			_, err := page.Perform(ctx, "", map[string]any{"kind": kind}, ActionOptions{})
			return err
		}
	}
	for name, call := range calls {
		err := call()
		var operationErr *OperationError
		if !HasCode(err, ErrCodeExpectationRequired) || !errors.As(err, &operationErr) || operationErr.Uncertain || len(operationErr.OperationID) != 36 {
			t.Fatalf("%s: %v", name, err)
		}
	}
	if dispatched.Load() != 0 {
		t.Fatalf("%d actions without an expectation reached the server", dispatched.Load())
	}
	for name, call := range map[string]func() error{
		"Goto":  func() error { return page.Goto(ctx, "https://example.com") },
		"Fill":  func() error { return page.Fill(ctx, "#user", "bob") },
		"Hover": func() error { return page.Hover(ctx, "#go") },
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
	record, err := page.Perform(callContext(t), "", map[string]any{"kind": "hover"}, ActionOptions{})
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
		func() error { return page.Fill(ctx, "#a", "v") },
		func() error { return page.HumanFill(ctx, "#a", "v") },
		func() error { return page.TypeInto(ctx, "#a", "v", expectText) },
		func() error { return page.FillWithMode(ctx, "#a", "v", "") },
		func() error { return page.TypeWithMode(ctx, "#a", "v", "", expectText) },
		func() error { return page.FillWithMode(ctx, "#a", "v", "bulk") },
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
	if err := page.Hover(context.Background(), "#a"); err != nil || <-timeouts != 30000 {
		t.Fatalf("unbounded action must send the 30s default: %v", err)
	}
	if err := page.Hover(context.Background(), "#a", ActionOptions{TimeoutMS: 1234}); err != nil || <-timeouts != 1234 {
		t.Fatalf("explicit action timeout must be sent unchanged: %v", err)
	}
	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Second)
	defer cancel()
	if err := page.Hover(ctx, "#a"); err != nil {
		t.Fatal(err)
	}
	if got := <-timeouts; got < 9000 || got > 10000 {
		t.Fatalf("a 20s context must leave the server a 10s action budget, got %vms", got)
	}
}

func TestRunningActionStopsAtItsDeadlineAsUncertain(t *testing.T) {
	var waits atomic.Int32
	var largestWait atomic.Int64
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		return nil, &rpcError{Code: ErrCodeUnknownMethod, Message: method}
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
	err := page.Hover(ctx, "#a")
	var operationErr *OperationError
	if !errors.As(err, &operationErr) || !operationErr.Uncertain || operationErr.Record.State != "running" || !HasCode(err, ErrCodeOperationRunning) {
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
					return nil, &rpcError{Code: ErrCodeInternal, Message: "close failed"}
				}
				return map[string]any{}, nil
			}
			return nil, &rpcError{Code: ErrCodeUnknownMethod, Message: method}
		})
		page, err := b.NewPage(callContext(t), "https://slow.example")
		if page != nil || !HasCode(err, "action_timeout") || closed.Load() != 1 {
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
					return nil, &rpcError{Code: ErrCodeInternal, Message: "close failed"}
				}
				return map[string]any{}, nil
			}
			return nil, &rpcError{Code: ErrCodeUnknownMethod, Message: method}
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

func TestWaitsUseTheDefaultTimeoutForZero(t *testing.T) {
	timeouts := make(chan float64, 4)
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		var request struct {
			Timeout float64 `json:"timeout"`
		}
		_ = json.Unmarshal(params, &request)
		timeouts <- request.Timeout
		return map[string]any{}, nil
	})
	ctx := callContext(t)
	for _, call := range []func() error{
		func() error { return page.WaitFor(ctx, "#a", 0) },
		func() error { return page.WaitForVisible(ctx, "#a", 0) },
		func() error { return page.WaitForText(ctx, "a", 0) },
	} {
		if err := call(); err != nil || <-timeouts != 30000 {
			t.Fatalf("zero wait timeout must send 30000: %v", err)
		}
	}
	if err := page.WaitFor(ctx, "#a", 1500*time.Millisecond); err != nil || <-timeouts != 1500 {
		t.Fatalf("explicit wait timeout: %v", err)
	}
	if err := page.WaitFor(ctx, "#a", -time.Second); err == nil {
		t.Fatal("negative wait timeout accepted")
	}
	if len(timeouts) != 0 {
		t.Fatal("negative wait timeout was dispatched")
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
		params any
		want   time.Duration
	}{
		{map[string]any{"pageId": "P1"}, 0},
		{map[string]any{"timeout": int64(200000)}, 200 * time.Second},
		{map[string]any{"options": ActionOptions{TimeoutMS: 300000}}, 300 * time.Second},
		{map[string]any{"action_timeout_ms": float64(1000), "timeout_ms": uint64(2000)}, 3 * time.Second},
		{map[string]any{"autoSolveCloudflare": map[string]any{"timeoutMs": int64(5000)}}, 5 * time.Second},
		{map[string]any{"timeout_ms": uint64(1 << 62)}, maxOperationWait},
	}
	for _, c := range cases {
		if got := requestedServerWait(c.params); got != c.want {
			t.Fatalf("requestedServerWait(%v) = %s, want %s", c.params, got, c.want)
		}
	}
}

func TestOperationRecoveryRejectsRecordsForOtherOperations(t *testing.T) {
	var waitParams string
	b := newFakeBrowser(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		if method == "operations.wait" {
			waitParams = string(params)
			return verifiedRecord("op1", "P1"), nil
		}
		return verifiedRecord("other", "P1"), nil
	})
	ctx := callContext(t)
	if _, err := b.WaitOperation(ctx, "op1", 0); err != nil || waitParams != `{"id":"op1"}` {
		t.Fatalf("zero wait must use the server default: %s %v", waitParams, err)
	}
	if _, err := b.Operation(ctx, "op1"); !HasCode(err, ErrCodeProtocol) {
		t.Fatalf("mismatched operation record accepted: %v", err)
	}
	if _, err := b.CancelOperation(ctx, "op1"); !HasCode(err, ErrCodeProtocol) {
		t.Fatalf("mismatched cancellation record accepted: %v", err)
	}
}

func TestAgentStepRejectsAnOperationRecordForAnotherPage(t *testing.T) {
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		operationID := operationIDOf(params)
		return map[string]any{"status": "completed", "operation_id": operationID, "operation": verifiedRecord(operationID, "P2")}, nil
	})
	_, err := page.AgentStep(callContext(t), AgentStepRequest{Action: map[string]any{"kind": "press_key", "key": "Tab"}})
	var operationErr *OperationError
	if !HasCode(err, ErrCodeProtocol) || !errors.As(err, &operationErr) || !operationErr.Uncertain {
		t.Fatalf("foreign operation record accepted: %v", err)
	}
}
