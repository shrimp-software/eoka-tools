package eoka

import (
	"context"
	"encoding/json"
	"errors"
	"reflect"
	"strings"
	"testing"
	"time"
)

func TestSaveScriptSendsSnakeCaseOptionsForThePage(t *testing.T) {
	var sent map[string]any
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		if method != opScriptSave {
			t.Fatalf("unexpected method %s", method)
		}
		if err := json.Unmarshal(params, &sent); err != nil {
			t.Fatal(err)
		}
		return map[string]any{"yaml": "name: Join\n", "name": "Join", "url": "https://example.test/", "steps": 2, "params": []string{"email"}, "warnings": []string{}}, nil
	})
	result, err := page.SaveScript(context.Background(), ScriptSaveOptions{Name: "Join", FromStep: 2, AllowUnstable: true})
	if err != nil {
		t.Fatal(err)
	}
	want := map[string]any{"pageId": page.ID(), "name": "Join", "from_step": float64(2), "allow_unstable": true}
	if !reflect.DeepEqual(sent, want) {
		t.Fatalf("params %#v", sent)
	}
	if result.YAML != "name: Join\n" || result.Steps != 2 || !reflect.DeepEqual(result.Params, []string{"email"}) {
		t.Fatalf("result %#v", result)
	}
}

func TestRunScriptSendsParamsAndTheRunDeadline(t *testing.T) {
	var sent map[string]any
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		if err := json.Unmarshal(params, &sent); err != nil {
			t.Fatal(err)
		}
		return map[string]any{"status": "verified_complete", "name": "Join", "total": 1, "completed": 1, "steps": []any{map[string]any{"index": 1, "action": "goto"}}, "remaining": []any{}}, nil
	})
	ctx, cancel := context.WithTimeout(context.Background(), time.Minute)
	defer cancel()
	result, err := page.RunScript(ctx, "name: Join\n", ScriptRunOptions{Params: map[string]string{"email": "a@example.test"}})
	if err != nil || result.Completed != 1 {
		t.Fatalf("%#v %v", result, err)
	}
	if ms, _ := sent["timeout_ms"].(float64); ms < 58000 || ms > 59000 || sent["yaml"] != "name: Join\n" || !reflect.DeepEqual(sent["params"], map[string]any{"email": "a@example.test"}) {
		t.Fatalf("params %#v", sent)
	}
}

func TestRunScriptDefaultsTheRunDeadline(t *testing.T) {
	var sent map[string]any
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		if err := json.Unmarshal(params, &sent); err != nil {
			t.Fatal(err)
		}
		return map[string]any{"status": "verified_complete", "name": "Join", "total": 0, "completed": 0, "steps": []any{}, "remaining": []any{}}, nil
	})
	if _, err := page.RunScript(context.Background(), "name: Join\n", ScriptRunOptions{}); err != nil {
		t.Fatal(err)
	}
	if sent["timeout_ms"] != float64(300000) {
		t.Fatalf("params %#v", sent)
	}
	if _, present := sent["params"]; present {
		t.Fatalf("empty params sent %#v", sent)
	}
	long, cancel := context.WithTimeout(context.Background(), time.Hour)
	defer cancel()
	if _, err := page.RunScript(long, "name: Join\n", ScriptRunOptions{}); err != nil || sent["timeout_ms"] != float64(300000) {
		t.Fatalf("an hour-long ctx lengthened the run: %#v %v", sent, err)
	}
	if _, err := page.RunScript(long, "name: Join\n", ScriptRunOptions{Timeout: 20 * time.Minute}); err != nil || sent["timeout_ms"] != float64(1200000) {
		t.Fatalf("Timeout 20m: %#v %v", sent, err)
	}
	if _, err := page.RunScript(long, "name: Join\n", ScriptRunOptions{Timeout: -time.Second}); !errors.Is(err, CodeInvalidParams) {
		t.Fatalf("negative Timeout: %v", err)
	}
}

func TestRunScriptReturnsTheFailedStepAndTheWayOn(t *testing.T) {
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		return map[string]any{
			"status": "outcome_unknown", "name": "Join", "total": 3, "completed": 1,
			"steps": []any{map[string]any{"index": 1, "action": "goto"}},
			"failed_step": map[string]any{
				"index": 2, "action": "click", "locator": `role:button "Join"`, "frame": "iframe (url https://auth.example.test/login)", "operation_id": "op-2", "status": "outcome_unknown",
				"error": map[string]any{"code": "expectation_failed", "message": "The expected text never appeared"},
			},
			"remaining": []any{map[string]any{"index": 3, "action": "fill"}},
			"next":      "Continue from step 2 by hand (agent.observe, then agent.step).",
		}, nil
	})
	result, err := page.RunScript(context.Background(), "name: Join\n", ScriptRunOptions{})
	var failed *ScriptRunError
	if !errors.As(err, &failed) {
		t.Fatalf("expected ScriptRunError, got %v", err)
	}
	if failed.Code() != "expectation_failed" || failed.OperationID() != "op-2" || result.FailedStep == nil || *result.FailedStep.Locator != `role:button "Join"` || *result.FailedStep.Frame != "iframe (url https://auth.example.test/login)" || len(result.Remaining) != 1 {
		t.Fatalf("%#v %#v", failed, result)
	}
	if !strings.Contains(err.Error(), "step 2 (click) after 1 of 3 steps") || !strings.Contains(err.Error(), "agent.step") {
		t.Fatalf("message %q", err.Error())
	}
}

func TestShowAndClearScriptReadTheSessionTrace(t *testing.T) {
	var methods []string
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		methods = append(methods, method)
		if method == opScriptShow {
			return map[string]any{"dropped": 0, "steps": []any{
				map[string]any{"index": 1, "command": "open", "step": "goto", "url": "https://example.test/"},
				map[string]any{"index": 2, "command": "click", "step": "perform", "action": map[string]any{"kind": "click"}, "frame": map[string]any{"url": "https://auth.example.test/login", "index": 1}},
			}}, nil
		}
		return map[string]any{"cleared": 2}, nil
	})
	trace, err := page.ShowScript(context.Background())
	if err != nil || len(trace.Steps) != 2 || trace.Steps[0].URL != "https://example.test/" || trace.Steps[1].Action["kind"] != "click" {
		t.Fatalf("%#v %v", trace, err)
	}
	if frame := trace.Steps[1].Frame; trace.Steps[0].Frame != nil || frame == nil || *frame.URL != "https://auth.example.test/login" || frame.Name != nil || *frame.Index != 1 {
		t.Fatalf("frame %#v", trace.Steps[1].Frame)
	}
	cleared, err := page.ClearScript(context.Background())
	if err != nil || cleared != 2 || !reflect.DeepEqual(methods, []string{opScriptShow, opScriptClear}) {
		t.Fatalf("%d %v %v", cleared, err, methods)
	}
}
