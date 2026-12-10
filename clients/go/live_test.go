package eoka

import (
	"context"
	"encoding/json"
	"errors"
	"testing"
	"time"
)

func TestHandoffSendsTheReasonAndDecodesTheLiveView(t *testing.T) {
	var sent map[string]any
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		if method != opLiveHandoff {
			t.Fatalf("unexpected method %s", method)
		}
		if err := json.Unmarshal(params, &sent); err != nil {
			t.Fatal(err)
		}
		return map[string]any{"url": "http://127.0.0.1:4100/#token", "control": true, "viewers": 0, "tab_id": "T", "handoff": map[string]any{"reason": "Enter the code", "state": "with_human", "requested_at_ms": 1}}, nil
	})
	view, err := page.Handoff(context.Background(), "Enter the code")
	if err != nil {
		t.Fatal(err)
	}
	if sent["reason"] != "Enter the code" || sent["pageId"] != page.ID() {
		t.Fatalf("params %#v", sent)
	}
	if !view.Control || view.Handoff == nil || view.Handoff.State != HandoffWithHuman || view.URL != "http://127.0.0.1:4100/#token" {
		t.Fatalf("view %#v", view)
	}
}

func TestWaitForHandbackSendsTheServerBudget(t *testing.T) {
	var sent map[string]any
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		if err := json.Unmarshal(params, &sent); err != nil {
			t.Fatal(err)
		}
		return map[string]any{"url": "u", "control": false, "viewers": 1, "handoff": map[string]any{"reason": "r", "state": "returned", "note": "done", "requested_at_ms": 1, "ended_at_ms": 2}}, nil
	})
	view, err := page.WaitForHandback(context.Background(), 0)
	if err != nil {
		t.Fatal(err)
	}
	if sent["timeout_ms"] != float64(30000) {
		t.Fatalf("params %#v", sent)
	}
	if view.Handoff.State != HandoffReturned || view.Handoff.Note != "done" || view.Handoff.EndedAtMs != 2 {
		t.Fatalf("view %#v", view)
	}
}

func TestWaitForHandbackRefusesBudgetsOutsideItsRange(t *testing.T) {
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		t.Fatalf("sent %s", method)
		return nil, nil
	})
	for _, timeout := range []time.Duration{-time.Second, 11 * time.Minute} {
		if _, err := page.WaitForHandback(context.Background(), timeout); !errors.Is(err, CodeInvalidParams) {
			t.Fatalf("%s: %v", timeout, err)
		}
	}
}

func TestStopLiveViewReturnsTheEndedHandoff(t *testing.T) {
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		if method != opLiveStop {
			t.Fatalf("unexpected method %s", method)
		}
		return map[string]any{"stopped": true, "handoff": map[string]any{"reason": "r", "state": "cancelled", "requested_at_ms": 1, "ended_at_ms": 2}}, nil
	})
	handoff, err := page.StopLiveView(context.Background())
	if err != nil || handoff == nil || handoff.State != HandoffCancelled {
		t.Fatalf("%#v %v", handoff, err)
	}
}
