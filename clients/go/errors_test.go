package eoka

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"testing"
	"time"
)

func TestCodesMatchWithErrorsIs(t *testing.T) {
	server := fmt.Errorf("click: %w", &Error{Class: ClassDialogOpen, Message: "an alert is open"})
	if !errors.Is(server, ClassDialogOpen) {
		t.Fatal("errors.Is should match a wrapped server error by its code")
	}
	if errors.Is(server, ClassNavigationPending) {
		t.Fatal("errors.Is matched a different code")
	}
	action := &OperationError{OperationID: "op", Err: codedError(CodeActionTimeout, "late")}
	if !errors.Is(action, CodeActionTimeout) || !errors.Is(action, CodeActionTimeout) {
		t.Fatal("errors.Is and HasCode should reach the code inside an OperationError")
	}
	blocked := serverError(ClassDialogOpen, "an alert is open", json.RawMessage(`{"detail":{"code":"dialog_open","message":"an alert is open"}}`))
	if !errors.Is(blocked, CodeDialogOpen) || !errors.Is(blocked, ClassDialogOpen) || blocked.Detail.Message != "an alert is open" {
		t.Fatal("a server error should match its class and its detail code")
	}
	if Text("Go").String() != "text:Go" || CSS("#a").String() != "css:#a" || Role("button").Named("Save").String() != "role:button:Save" || ID("q").String() != "id:q" {
		t.Fatal("Locator.String should give the one-line form")
	}
	script := &ScriptRunError{}
	if !errors.Is(script, CodeScriptStepFailed) {
		t.Fatal("a ScriptRunError without a failed step should match script_step_failed")
	}
}

func TestLocalValidationErrorsCarryInvalidParams(t *testing.T) {
	_, err := Launch(context.Background(), WithViewport(0, 10), WithServerPath("/nonexistent"))
	if !errors.Is(err, ClassInvalidParams) {
		t.Fatalf("Launch with a zero viewport returned %v, want InvalidParams", err)
	}
	_, err = Connect(context.Background(), "http://localhost:9222", WithServerPath("/nonexistent"))
	if !errors.Is(err, ClassInvalidParams) {
		t.Fatalf("Connect with an http endpoint returned %v, want InvalidParams", err)
	}
}

func TestErrorMessagesNameTheCodeOnce(t *testing.T) {
	err := &OperationError{OperationID: "op", Err: &Error{Class: ClassInvalidParams, Message: "bad locator"}}
	if got := err.Error(); got != "eoka: operation op: InvalidParams: bad locator" {
		t.Fatalf("Error() = %q", got)
	}
	if got := CodeActionTimeout.Error(); got != "eoka: action_timeout" {
		t.Fatalf("Code.Error() = %q", got)
	}
}

func TestLocatorsMarshalToTheWireForm(t *testing.T) {
	for locator, want := range map[Locator]string{
		CSS("#email"):                      `{"query":{"kind":"css","selector":"#email"}}`,
		CSS("a:hover"):                     `{"query":{"kind":"css","selector":"a:hover"}}`,
		CSS("#email"):                      `{"query":{"kind":"css","selector":"#email"}}`,
		CSS("label:first-child"):           `{"query":{"kind":"css","selector":"label:first-child"}}`,
		mustParse("text:Go"):               `{"query":{"kind":"text","text":"Go"}}`,
		mustParse("css:a"):                 `{"query":{"kind":"css","selector":"a"}}`,
		mustParse("role:button:Save"):      `{"query":{"kind":"role","role":"button","name":"Save"}}`,
		Text("Sign in"):                    `{"query":{"kind":"text","text":"Sign in"}}`,
		Text("Sign in").Exact():            `{"query":{"kind":"text","text":"Sign in","exact":true}}`,
		Role("button").Named("Save"):       `{"query":{"kind":"role","role":"button","name":"Save"}}`,
		Role("button").Named("OK").Exact(): `{"query":{"kind":"role","role":"button","name":"OK","exact":true}}`,
		Role("dialog"):                     `{"query":{"kind":"role","role":"dialog"}}`,
		Label("Email"):                     `{"query":{"kind":"label","text":"Email"}}`,
		Placeholder("Search"):              `{"query":{"kind":"placeholder","text":"Search"}}`,
		ID("q"):                            `"id:q"`,
	} {
		got, err := json.Marshal(locator)
		if err != nil || string(got) != want {
			t.Errorf("%s marshals to %s (%v), want %s", locator, got, err, want)
		}
	}
	for _, misuse := range []Locator{Placeholder("Search").Exact(), CSS("#a").Named("x"), {}} {
		if _, err := json.Marshal(misuse); !errors.Is(err, CodeInvalidParams) {
			t.Errorf("%s marshals without invalid_params: %v", misuse, err)
		}
	}
	action, _ := json.Marshal(Click{Target: Text("Go"), Human: true})
	if string(action) != `{"human":true,"kind":"click","target":{"query":{"kind":"text","text":"Go"}}}` {
		t.Errorf("Click marshals to %s", action)
	}
}

func TestParseLocatorRefusesALineWithoutAPrefix(t *testing.T) {
	for _, line := range []string{"#save", "Save", "", "xpath://a"} {
		if _, err := ParseLocator(line); !errors.Is(err, CodeInvalidParams) {
			t.Errorf("ParseLocator(%q) = %v, want invalid_params", line, err)
		}
	}
}

func TestLocatorStringRoundTripsThroughParseLocator(t *testing.T) {
	for _, locator := range []Locator{
		CSS("#a"), CSS("a:hover"), Text("Go"), Text("Go").Exact(), Label("Email").Exact(),
		Role("button"), Role("button").Named("Save"), Role("button").Named("OK").Exact(),
		Placeholder("Search"), ID("q"), Text("x (exact)"), Text("a=b"), Label("k:v"), Role("button").Named("a:b").Exact(),
	} {
		parsed, err := ParseLocator(locator.String())
		if err != nil {
			t.Fatalf("ParseLocator(%q): %v", locator.String(), err)
		}
		want, _ := json.Marshal(locator)
		got, err := json.Marshal(parsed)
		if err != nil || string(got) != string(want) {
			t.Errorf("ParseLocator(%q) = %s (%v), want %s", locator.String(), got, err, want)
		}
	}
}

func TestErrorBlockerDecodesTheDialog(t *testing.T) {
	blocked := serverError(ClassDialogOpen, "open", json.RawMessage(`{"detail":{"code":"dialog_open","message":"open"},"blocker":{"kind":"dialog","dialogType":"prompt","message":"name?","url":"https://a.test/","elapsedMs":1500}}`))
	got := blocked.Blocker()
	if got == nil || *got != (PageBlocker{Kind: "dialog", DialogType: "prompt", Message: "name?", URL: "https://a.test/", Elapsed: 1500 * time.Millisecond}) {
		t.Fatalf("Blocker() = %+v", got)
	}
	if serverError(ClassInternal, "x", nil).Blocker() != nil {
		t.Fatal("an error without a blocker must return nil")
	}
}

func TestNotSentSeparatesUnsentFromMaybeSent(t *testing.T) {
	if !NotSent(fmt.Errorf("call: %w", &notSent{err: errors.New("closed")})) {
		t.Fatal("a notSent error must report NotSent")
	}
	if !NotSent(invalidArgument("bad")) {
		t.Fatal("a local argument error must report NotSent")
	}
	if NotSent(serverError(ClassInvalidParams, "bad", json.RawMessage(`{"detail":{"code":"invalid_params","message":"bad"}}`))) {
		t.Fatal("a server rejection must not report NotSent")
	}
	if NotSent(context.DeadlineExceeded) {
		t.Fatal("a deadline must not report NotSent")
	}
}
