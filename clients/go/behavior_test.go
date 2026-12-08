package eoka

import (
	"context"
	"encoding/json"
	"errors"
	"testing"
)

func TestDoAppliesHumanAndInputModeToAnyAction(t *testing.T) {
	actions := make(chan map[string]any, 4)
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		var request struct {
			OperationID string         `json:"operation_id"`
			Action      map[string]any `json:"action"`
		}
		_ = json.Unmarshal(params, &request)
		actions <- request.Action
		return verifiedRecord(request.OperationID, "P1"), nil
	})
	ctx := callContext(t)
	if _, err := page.Do(ctx, Click{Target: CSS("#a")}, Human(), expectText); err != nil {
		t.Fatal(err)
	}
	if got := <-actions; got["human"] != true {
		t.Fatalf("Do with Human sent %v", got)
	}
	if _, err := page.Do(ctx, Fill{Target: CSS("#a"), Value: "x"}, Human()); err != nil {
		t.Fatal(err)
	}
	if got := <-actions; got["input_mode"] != "human" {
		t.Fatalf("Do Fill with Human sent %v", got)
	}
	if _, err := page.Do(ctx, Fill{Target: CSS("#a"), Value: "x", Mode: InputBulk}, Human()); err != nil {
		t.Fatal(err)
	}
	if got := <-actions; got["input_mode"] != "bulk" {
		t.Fatalf("an explicit Fill mode should win, sent %v", got)
	}
}

func TestInvokeLeavesTheCallersParamsAlone(t *testing.T) {
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		return map[string]any{}, nil
	})
	params := map[string]any{"selector": "#a"}
	if err := page.Invoke(callContext(t), OpExists, params, nil); err != nil {
		t.Fatal(err)
	}
	if len(params) != 1 {
		t.Fatalf("Invoke changed the caller's map: %v", params)
	}
}

func TestEndedSessionsMatchErrClosedAndCancelledSendsAreCertain(t *testing.T) {
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		return map[string]any{}, nil
	})
	page.b.t.shutdown()
	err := page.Invoke(callContext(t), OpExists, nil, nil)
	if !errors.Is(err, ErrClosed) {
		t.Fatalf("a call after shutdown returned %v, want ErrClosed", err)
	}
	_, err = page.Click(callContext(t), CSS("#a"), expectSaved)
	var operationErr *OperationError
	if !errors.As(err, &operationErr) || operationErr.Uncertain || !errors.Is(err, ErrClosed) {
		t.Fatalf("a click refused before sending must not be uncertain: %v", err)
	}
	cancelled, cancel := context.WithCancel(context.Background())
	cancel()
	live := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		return map[string]any{}, nil
	})
	_, err = live.Click(cancelled, CSS("#a"), expectSaved)
	if !errors.As(err, &operationErr) || operationErr.Uncertain {
		t.Fatalf("a click cancelled before sending must not be uncertain: %v", err)
	}
}

func TestOpsCallCatalogOperationsWithTypedInputAndResult(t *testing.T) {
	requests := make(chan map[string]any, 2)
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		var request map[string]any
		_ = json.Unmarshal(params, &request)
		request["method"] = method
		requests <- request
		if method == OpCookies {
			return []map[string]any{{"name": "sid", "value": "1", "domain": "a.test", "path": "/", "httpOnly": true, "secure": true}}, nil
		}
		return "accepted", nil
	})
	cookies, err := page.Ops().Cookies(callContext(t))
	if err != nil || len(cookies) != 1 || cookies[0].Name != "sid" || !cookies[0].HTTPOnly {
		t.Fatalf("Cookies() = %+v, %v", cookies, err)
	}
	if got := <-requests; got["pageId"] != "P1" {
		t.Fatalf("cookies request %v", got)
	}
	answer := "Ada"
	if _, err := page.Ops().DialogAccept(callContext(t), DialogAcceptInput{PromptText: &answer}); err != nil {
		t.Fatal(err)
	}
	if got := <-requests; got["method"] != OpDialogAccept || got["prompt_text"] != "Ada" || got["pageId"] != "P1" {
		t.Fatalf("dialog.accept request %v", got)
	}
}
