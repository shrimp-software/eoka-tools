package eoka_test

import (
	"context"
	"encoding/json"
	"testing"
	"time"

	eoka "github.com/shrimp-software/eoka-tools/clients/go"
	"github.com/shrimp-software/eoka-tools/clients/go/ops"
)

func TestClientCallsCatalogOperationsWithTypedInputAndResult(t *testing.T) {
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	requests := make(chan map[string]any, 2)
	page := eoka.FakePage(t, func(method string, params json.RawMessage) any {
		var request map[string]any
		_ = json.Unmarshal(params, &request)
		request["method"] = method
		requests <- request
		if method == ops.MethodCookies {
			return []map[string]any{{"name": "sid", "value": "1", "domain": "a.test", "path": "/", "httpOnly": true, "secure": true}}
		}
		return "accepted"
	})
	client := ops.New(page)
	cookies, err := client.Cookies(ctx)
	if err != nil || len(cookies) != 1 || cookies[0].Name != "sid" || !cookies[0].HTTPOnly {
		t.Fatalf("Cookies() = %+v, %v", cookies, err)
	}
	if got := <-requests; got["pageId"] != "P1" {
		t.Fatalf("cookies request %v", got)
	}
	answer := "Ada"
	if _, err := client.DialogAccept(ctx, ops.DialogAcceptInput{PromptText: &answer}); err != nil {
		t.Fatal(err)
	}
	if got := <-requests; got["method"] != ops.MethodDialogAccept || got["prompt_text"] != "Ada" || got["pageId"] != "P1" {
		t.Fatalf("dialog.accept request %v", got)
	}
}
