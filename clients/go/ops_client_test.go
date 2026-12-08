package eoka_test

import (
	"context"
	"encoding/json"
	"reflect"
	"strings"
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

func TestEveryCatalogMethodCallsItsOperation(t *testing.T) {
	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()
	var seen string
	page := eoka.FakePage(t, func(method string, params json.RawMessage) any {
		var request map[string]any
		_ = json.Unmarshal(params, &request)
		if request["pageId"] != "P1" {
			return map[string]any{"bad": "pageId"}
		}
		seen = method
		return nil
	})
	eoka.Advertise(page, ops.Methods()...)
	byGoName := map[string]string{}
	for _, method := range ops.Methods() {
		byGoName[strings.NewReplacer(".", "", "_", "").Replace(method)] = method
	}
	client := reflect.ValueOf(ops.New(page))
	if client.NumMethod() != len(ops.Methods()) {
		t.Fatalf("ops.Client has %d methods for %d catalog operations", client.NumMethod(), len(ops.Methods()))
	}
	for i := range client.NumMethod() {
		name := client.Type().Method(i).Name
		want, ok := byGoName[strings.ToLower(name)]
		if !ok {
			t.Fatalf("ops.Client.%s matches no catalog operation", name)
		}
		method := client.Method(i)
		args := []reflect.Value{reflect.ValueOf(ctx)}
		for a := 1; a < method.Type().NumIn(); a++ {
			args = append(args, reflect.Zero(method.Type().In(a)))
		}
		seen = ""
		results := method.Call(args)
		if err, _ := results[len(results)-1].Interface().(error); err != nil {
			t.Fatalf("ops.Client.%s: %v", name, err)
		}
		if seen != want {
			t.Fatalf("ops.Client.%s called %q, want %q", name, seen, want)
		}
	}
}
