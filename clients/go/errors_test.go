package eoka

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"testing"
)

func TestCodesMatchWithErrorsIs(t *testing.T) {
	server := fmt.Errorf("click: %w", &Error{Code: ErrCodeDialogOpen, Message: "an alert is open"})
	if !errors.Is(server, ErrCodeDialogOpen) {
		t.Fatal("errors.Is should match a wrapped server error by its code")
	}
	if errors.Is(server, ErrCodeNavigationPending) {
		t.Fatal("errors.Is matched a different code")
	}
	action := &OperationError{OperationID: "op", Err: &Error{Code: CodeActionTimeout, Message: "late"}}
	if !errors.Is(action, CodeActionTimeout) || !HasCode(action, CodeActionTimeout) {
		t.Fatal("errors.Is and HasCode should reach the code inside an OperationError")
	}
	blocked := serverError(ErrCodeDialogOpen, "an alert is open", json.RawMessage(`{"detail":{"code":"dialog_open","message":"an alert is open"}}`))
	if !errors.Is(blocked, CodeDialogOpen) || !errors.Is(blocked, ErrCodeDialogOpen) || blocked.Detail.Message != "an alert is open" {
		t.Fatal("a server error should match its class and its detail code")
	}
	if Text("Go").String() != "text:Go" || CSS("#a").String() != "css:#a" {
		t.Fatal("Locator.String should give the one-line form")
	}
	script := &ScriptRunError{}
	if !errors.Is(script, ErrCodeScriptStepFailed) {
		t.Fatal("a ScriptRunError without a failed step should match script_step_failed")
	}
}

func TestLocalValidationErrorsCarryInvalidParams(t *testing.T) {
	_, err := Launch(context.Background(), WithViewport(0, 10), WithServerPath("/nonexistent"))
	if !errors.Is(err, ErrCodeInvalidParams) {
		t.Fatalf("Launch with a zero viewport returned %v, want InvalidParams", err)
	}
	_, err = Connect(context.Background(), "http://localhost:9222", WithServerPath("/nonexistent"))
	if !errors.Is(err, ErrCodeInvalidParams) {
		t.Fatalf("Connect with an http endpoint returned %v, want InvalidParams", err)
	}
}

func TestErrorMessagesNameTheCodeOnce(t *testing.T) {
	err := &OperationError{OperationID: "op", Err: &Error{Code: ErrCodeInvalidParams, Message: "bad locator"}}
	if got := err.Error(); got != "operation op: eoka: InvalidParams: bad locator" {
		t.Fatalf("Error() = %q", got)
	}
	if got := CodeActionTimeout.Error(); got != "eoka: action_timeout" {
		t.Fatalf("Code.Error() = %q", got)
	}
}

func TestLocatorsMarshalToTheWireForm(t *testing.T) {
	for locator, want := range map[Locator]string{
		"#email":                `{"query":{"kind":"css","selector":"#email"}}`,
		"a:hover":               `{"query":{"kind":"css","selector":"a:hover"}}`,
		CSS("#email"):           `{"query":{"kind":"css","selector":"#email"}}`,
		"label:first-child":     `{"query":{"kind":"css","selector":"label:first-child"}}`,
		ParseLocator("text:Go"): `"text:Go"`,
		ParseLocator("css:a"):   `{"query":{"kind":"css","selector":"a"}}`,
		ParseLocator("#a"):      `{"query":{"kind":"css","selector":"#a"}}`,
		Text("Sign in"):         `"text:Sign in"`,
		Role("button", "Save"):  `"role:button:Save"`,
		Role("dialog"):          `"role:dialog"`,
		Label("Email"):          `"label:Email"`,
		Placeholder("Search"):   `"placeholder:Search"`,
		ID("q"):                 `"id:q"`,
	} {
		got, err := json.Marshal(locator)
		if err != nil || string(got) != want {
			t.Errorf("%s marshals to %s (%v), want %s", locator, got, err, want)
		}
	}
	action, _ := json.Marshal(Click{Target: Text("Go"), Human: true})
	if string(action) != `{"human":true,"kind":"click","target":"text:Go"}` {
		t.Errorf("Click marshals to %s", action)
	}
}
