package eoka

import (
	"context"
	"encoding/json"
	"errors"
	"reflect"
	"testing"
	"time"
)

func TestBrowserOperationsListsRecords(t *testing.T) {
	var sent map[string]any
	b := newFakeBrowser(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		if method != "operations.list" {
			return nil, &rpcError{Code: ClassUnknownMethod, Message: method}
		}
		sent = map[string]any{}
		_ = json.Unmarshal(params, &sent)
		return []any{verifiedRecord("op2", "P1"), verifiedRecord("op1", "P1")}, nil
	})
	ctx := callContext(t)
	records, err := b.Operations(ctx, OperationListOptions{})
	if err != nil || len(records) != 2 || records[0].ID != "op2" || records[1].Outcome != OutcomeVerifiedComplete || len(sent) != 0 {
		t.Fatalf("%#v %#v %v", records, sent, err)
	}
	before := time.UnixMilli(1_700_000_000_000)
	if _, err := b.Operations(ctx, OperationListOptions{Limit: 5, Before: before}); err != nil || sent["limit"] != float64(5) || sent["before_ms"] != float64(1_700_000_000_000) {
		t.Fatalf("%#v %v", sent, err)
	}
	if _, err := b.Operations(ctx, OperationListOptions{Limit: -1}); !errors.Is(err, CodeInvalidParams) {
		t.Fatalf("negative limit: %v", err)
	}
}

func TestPageFramesAndClickShadowAreTyped(t *testing.T) {
	var sent map[string]any
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		sent = map[string]any{}
		_ = json.Unmarshal(params, &sent)
		switch method {
		case "frames":
			return []any{map[string]any{"id": "F1", "url": "https://a.test/"}, map[string]any{"id": "F2", "url": "https://b.test/", "name": "pay"}}, nil
		case "click_shadow":
			return map[string]any{"frame_id": "F2", "selector": "#buy", "x": 10.5, "y": 20}, nil
		}
		return nil, &rpcError{Code: ClassUnknownMethod, Message: method}
	})
	ctx := context.Background()
	frames, err := page.Frames(ctx)
	if err != nil || !reflect.DeepEqual(frames, []FrameInfo{{ID: "F1", URL: "https://a.test/"}, {ID: "F2", URL: "https://b.test/", Name: "pay"}}) || sent["pageId"] == nil {
		t.Fatalf("%#v %#v %v", frames, sent, err)
	}
	click, err := page.ClickShadow(ctx, "#buy", ClickShadowOptions{FrameID: "F2"})
	if err != nil || click != (ShadowClick{FrameID: "F2", Selector: "#buy", X: 10.5, Y: 20}) || sent["frame_id"] != "F2" || sent["timeout_ms"] != float64(10000) {
		t.Fatalf("%#v %#v %v", click, sent, err)
	}
	short, cancel := context.WithTimeout(ctx, 2*time.Second)
	defer cancel()
	if _, err := page.ClickShadow(short, "#buy", ClickShadowOptions{Timeout: time.Minute}); err != nil || sent["frame_id"] != nil {
		t.Fatalf("%#v %v", sent, err)
	} else if ms := sent["timeout_ms"].(float64); ms < 1700 || ms > 1800 {
		t.Fatalf("a 2s ctx sent timeout_ms %v", ms)
	}
	if _, err := page.ClickShadow(ctx, "#buy", ClickShadowOptions{Timeout: -1}); !errors.Is(err, CodeInvalidParams) {
		t.Fatalf("negative timeout: %v", err)
	}
}
