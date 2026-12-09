package eoka

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"net/http/httptest"
	"os"
	"strings"
	"testing"
	"time"
)

func TestReliabilityRealBrowser(t *testing.T) {
	serverPath := os.Getenv("EOKA_RELIABILITY_SERVER")
	if serverPath == "" {
		t.Skip("set EOKA_RELIABILITY_SERVER and EOKA_RELIABILITY_CHROME")
	}
	ctx, cancel := context.WithTimeout(context.Background(), 60*time.Second)
	defer cancel()
	fixture := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "text/html")
		_, _ = w.Write([]byte(`<label>Name<input id=name oninput="events++"></label><button onclick="document.querySelector('#status').textContent='Saved '+document.querySelector('#name').value">Save</button><p id=status></p><script>window.events=0</script>`))
	}))
	defer fixture.Close()
	browser, err := Launch(ctx, WithServerPath(serverPath), WithExecutablePath(os.Getenv("EOKA_RELIABILITY_CHROME")), WithHeadless(true))
	if err != nil {
		t.Fatal(err)
	}
	defer browser.Close(context.Background())
	page, err := browser.NewPage(ctx, fixture.URL)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := page.Fill(ctx, CSS("#name"), "aé😀"); err != nil {
		t.Fatal(err)
	}
	count, err := EvaluateAs[int](ctx, page, "()=>window.events")
	if err != nil || count != 3 {
		t.Fatalf("sequential input: %d %v", count, err)
	}
	if _, err := page.Fill(ctx, CSS("#name"), "bulk", WithInputMode(InputBulk)); err != nil {
		t.Fatal(err)
	}
	count, err = EvaluateAs[int](ctx, page, "()=>window.events")
	if err != nil || count != 4 {
		t.Fatalf("bulk replacement must emit one input event: %d %v", count, err)
	}
	if _, err := page.Fill(ctx, CSS("#name"), "ok", Human()); err != nil {
		t.Fatal(err)
	}
	value, err := EvaluateAs[string](ctx, page, "()=>document.querySelector('#name').value")
	if err != nil || value != "ok" {
		t.Fatalf("human fill: %q %v", value, err)
	}
	if _, err := page.Fill(ctx, Label("Name"), "Ada"); err != nil {
		t.Fatalf("fill by label: %v", err)
	}
	receipt, err := page.Click(ctx, Role("button").Named("Save"), ExpectText(CSS("#status"), "Saved Ada"))
	if err != nil || receipt.Outcome != OutcomeVerifiedComplete || receipt.Dispatch != DispatchAcknowledged {
		t.Fatalf("click by role: %+v %v", receipt, err)
	}
	if err := page.WaitUntil(ctx, ExpectText(CSS("#status"), "Saved Ada")); err != nil {
		t.Fatalf("WaitUntil: %v", err)
	}
	if err := page.WaitForVisible(ctx, Role("button").Named("Save")); err != nil {
		t.Fatalf("WaitForVisible by role: %v", err)
	}
	sum, err := EvaluateAs[int](ctx, page, "(a, b) => a + b", 2, 3)
	if err != nil || sum != 5 {
		t.Fatalf("EvaluateAs with arguments: %d %v", sum, err)
	}
	for i := 0; i < 2; i++ {
		value, err := page.Evaluate(ctx, "value=>{const local=value;return local}", map[string]any{"quoted": "é😀\""})
		if err != nil {
			t.Fatal(err)
		}
		var result map[string]string
		if err := json.Unmarshal(value, &result); err != nil || result["quoted"] != "é😀\"" {
			t.Fatalf("function args: %s %v", value, err)
		}
	}
	if err := page.Execute(ctx, "async()=>{throw new Error('fixture-exception')}"); err == nil || !strings.Contains(err.Error(), "fixture-exception") {
		t.Fatalf("exception: %v", err)
	}
	view, err := page.AgentObserve(ctx, AgentObserveOptions{})
	if err != nil || len(view.Controls) != 2 || !view.Controls[0].Editable {
		t.Fatalf("view: %#v %v", view, err)
	}
	if err := page.Execute(ctx, "()=>{const b=document.createElement('button');b.id='go';b.textContent='go';b.onclick=()=>{b.textContent='done'};document.body.append(b)}"); err != nil {
		t.Fatal(err)
	}
	if _, err := page.Click(ctx, CSS("#go"), nil); !errors.Is(err, CodeExpectationRequired) {
		t.Fatalf("click without expectation: %v", err)
	}
	if _, err := page.Click(ctx, CSS("#go"), ExpectText(CSS("#go"), "done")); err != nil {
		t.Fatalf("verified click: %v", err)
	}
	if _, err := browser.NewPage(ctx, "http://127.0.0.1:1/", ActionOptions{Timeout: 5 * time.Second}); err == nil {
		t.Fatal("navigation to a closed port must fail")
	}
	tabs, err := browser.Tabs(ctx)
	if err != nil || len(tabs) != 1 {
		t.Fatalf("NewPage must leave no extra tab after its navigation fails: %d tabs, %v", len(tabs), err)
	}
	stepped, err := page.AgentStep(ctx, AgentStepRequest{Action: Fill{Target: Label("Name"), Value: "Grace"}})
	if err != nil || stepped.Status != "verified_complete" || stepped.Observation == nil {
		t.Fatalf("agent step by label: %+v %v", stepped, err)
	}
	record, err := page.Perform(ctx, Fill{Target: CSS("#name"), Value: "later"})
	if err != nil {
		t.Fatalf("perform: %v", err)
	}
	recovered, err := browser.WaitOperation(ctx, record.ID)
	if err != nil || recovered.Outcome != OutcomeVerifiedComplete {
		t.Fatalf("recovering an operation by ID: %+v %v", recovered, err)
	}
	browser.t.loseReply = func(method string) bool { return method == "actions.perform" }
	short, cancelShort := context.WithTimeout(ctx, 3*time.Second)
	lostID := NewOperationID()
	_, err = page.Fill(short, CSS("#name"), "Lin", WithOperationID(lostID))
	cancelShort()
	browser.t.loseReply = nil
	var lost *OperationError
	if !errors.As(err, &lost) || !lost.Uncertain || lost.OperationID != lostID || NotSent(err) {
		t.Fatalf("a lost reply must be an uncertain OperationError: %v", err)
	}
	recovered, err = browser.WaitOperation(ctx, lostID)
	if err != nil || recovered.Outcome != OutcomeVerifiedComplete {
		t.Fatalf("recovering after a lost reply: %+v %v", recovered, err)
	}
	if value, err := EvaluateAs[string](ctx, page, "()=>document.querySelector('#name').value"); err != nil || value != "Lin" {
		t.Fatalf("the recovered fill must have landed: %q %v", value, err)
	}
	if err := page.Execute(ctx, "()=>{setTimeout(()=>alert('are you sure?'),0)}"); err != nil {
		t.Fatal(err)
	}
	time.Sleep(200 * time.Millisecond)
	_, err = page.Title(ctx)
	var blocked *Error
	if !errors.As(err, &blocked) || !errors.Is(err, ClassDialogOpen) {
		t.Fatalf("a read on a page with an open alert: %v", err)
	}
	if blocker := blocked.Blocker(); blocker == nil || blocker.Kind != "dialog" || blocker.Message != "are you sure?" {
		t.Fatalf("Blocker() = %+v", blocker)
	}
	if !strings.Contains(err.Error(), "DialogAccept") {
		t.Fatalf("the dialog error must name the Go call that clears it: %v", err)
	}
	if err := page.Invoke(ctx, "dialog.accept", map[string]any{}, nil); err != nil {
		t.Fatalf("accepting the dialog: %v", err)
	}
}

func TestReliabilityCancelledWaitFreesThePage(t *testing.T) {
	serverPath := os.Getenv("EOKA_RELIABILITY_SERVER")
	if serverPath == "" {
		t.Skip("set EOKA_RELIABILITY_SERVER and EOKA_RELIABILITY_CHROME")
	}
	ctx, cancel := context.WithTimeout(context.Background(), 60*time.Second)
	defer cancel()
	browser, err := Launch(ctx, WithServerPath(serverPath), WithExecutablePath(os.Getenv("EOKA_RELIABILITY_CHROME")), WithHeadless(true))
	if err != nil {
		t.Fatal(err)
	}
	defer browser.Close(context.Background())
	page, err := browser.NewPage(ctx, "about:blank")
	if err != nil {
		t.Fatal(err)
	}
	waits := map[string]func(context.Context) error{
		"WaitFor": func(ctx context.Context) error { return page.WaitFor(ctx, "#never", Timeout(20*time.Second)) },
		"Evaluate": func(ctx context.Context) error {
			_, err := page.Evaluate(ctx, "() => new Promise(() => {})")
			return err
		},
	}
	for name, wait := range waits {
		waitCtx, stop := context.WithCancel(ctx)
		time.AfterFunc(300*time.Millisecond, stop)
		if err := wait(waitCtx); !errors.Is(err, context.Canceled) {
			t.Fatalf("%s: cancelling must return context.Canceled, got %v", name, err)
		}
		started := time.Now()
		if _, err := page.Title(ctx); err != nil {
			t.Fatal(err)
		}
		if took := time.Since(started); took > 3*time.Second {
			t.Fatalf("%s: the page stayed busy %s after the call was cancelled", name, took)
		}
	}
}
