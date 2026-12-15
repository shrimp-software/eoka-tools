package eoka

import (
	"context"
	"encoding/base64"
	"encoding/json"
	"errors"
	"math"
	"strings"
	"sync/atomic"
	"testing"
	"time"
)

func newFakePage(t *testing.T, handle fakeHandler) *Page {
	t.Helper()
	b := newFakeBrowser(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		var p map[string]any
		_ = json.Unmarshal(params, &p)
		if p["pageId"] != "P1" {
			return nil, &rpcError{Code: ClassInvalidPage, Message: "bad pageId"}
		}
		return handle(id, method, params)
	})
	return &Page{id: "P1", b: b}
}

func TestPageNoResultMethods(t *testing.T) {
	seen := map[string]bool{}
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		var request map[string]any
		_ = json.Unmarshal(params, &request)
		if method == "actions.perform" {
			a := request["action"].(map[string]any)
			method = "action " + a["kind"].(string)
			if a["human"] == true {
				method += " human"
			}
			if mode, ok := a["input_mode"].(string); ok {
				method += " " + mode
			}
		}
		seen[method] = true
		if operationID, ok := request["operation_id"].(string); ok {
			return verifiedRecord(operationID, "P1"), nil
		}
		return map[string]any{}, nil
	})

	ctx := context.Background()
	checks := []struct {
		name string
		call func() error
	}{
		{"action navigate", func() error { return discard(page.Goto(ctx, "https://example.com")) }},
		{"action click", func() error { return discard(page.Click(ctx, CSS("#go"), expectSaved)) }},
		{"action click human", func() error { return discard(page.Click(ctx, CSS("#go"), expectSaved, Human())) }},
		{"action click", func() error { return discard(page.Click(ctx, Text("Go"), expectSaved)) }},
		{"action click human", func() error { return discard(page.Click(ctx, Text("Go"), expectSaved, Human())) }},
		{"action fill", func() error { return discard(page.Fill(ctx, CSS("#user"), "bob")) }},
		{"action fill sequential", func() error {
			return discard(page.Fill(ctx, CSS("#user"), "bob", WithInputMode(InputSequential)))
		}},
		{"action fill human", func() error { return discard(page.Fill(ctx, CSS("#user"), "bob", Human())) }},
		{"action fill bulk", func() error { return discard(page.Fill(ctx, CSS("#user"), "bob", WithInputMode(InputBulk))) }},
		{"action type", func() error { return discard(page.Type(ctx, CSS("#user"), "bob", expectSaved)) }},
		{"wait", func() error { return page.WaitFor(ctx, "#go") }},
		{"wait", func() error { return page.WaitForVisible(ctx, CSS("#go")) }},
		{"wait", func() error { return page.WaitUntil(ctx, ExpectText(Text("Ready"), "Ready")) }},
		{"wait", func() error { return page.WaitForText(ctx, "hello") }},
		{"exec", func() error { return page.Execute(ctx, "1+1") }},
		{"exec", func() error { return page.ExecuteRaw(ctx, "void 0") }},
		{"action select", func() error { return discard(page.Select(ctx, CSS("#opt"), "a")) }},
		{"action select_text", func() error { return discard(page.Do(ctx, SelectText{Target: CSS("#opt"), Text: "A"})) }},
		{"action hover", func() error { return discard(page.Hover(ctx, CSS("#go"))) }},
		{"action press_key", func() error { return discard(page.PressKey(ctx, "Enter", expectSaved)) }},
		{"mouse.down", func() error { return page.MouseDown(ctx, 10, 20, MouseButtonLeft) }},
		{"mouse.move", func() error { return page.MouseMove(ctx, 20, 30) }},
		{"mouse.up", func() error { return page.MouseUp(ctx, 20, 30, MouseButtonLeft) }},
		{"key.down", func() error { return page.KeyDown(ctx, "Shift") }},
		{"key.up", func() error { return page.KeyUp(ctx, "Shift") }},
		{"release_all_inputs", func() error { return page.ReleaseAllInputs(ctx) }},
		{"browser.close_tab", func() error { return page.Close(ctx) }},
	}

	for _, c := range checks {
		if err := c.call(); err != nil {
			t.Fatalf("%s: %v", c.name, err)
		}
		if !seen[c.name] {
			t.Fatalf("%s: server never saw the expected method", c.name)
		}
	}
}

func TestPageGetters(t *testing.T) {
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		switch method {
		case "text":
			return "hello world", nil
		case "content":
			return "<html></html>", nil
		case "info":
			return map[string]any{"title": "Example Domain", "url": "https://example.com/"}, nil
		case "get_text":
			return "Click me", nil
		case "exists":
			return map[string]any{"exists": true}, nil
		}
		return nil, &rpcError{Code: ClassUnknownMethod, Message: method}
	})

	ctx := context.Background()

	if v, err := page.Text(ctx); err != nil || v != "hello world" {
		t.Fatalf("Text: %q, %v", v, err)
	}
	if v, err := page.Content(ctx); err != nil || v != "<html></html>" {
		t.Fatalf("Content: %q, %v", v, err)
	}
	if v, err := page.Title(ctx); err != nil || v != "Example Domain" {
		t.Fatalf("Title: %q, %v", v, err)
	}
	if v, err := page.URL(ctx); err != nil || v != "https://example.com/" {
		t.Fatalf("URL: %q, %v", v, err)
	}
	if v, err := page.GetText(ctx, "a"); err != nil || v != "Click me" {
		t.Fatalf("GetText: %q, %v", v, err)
	}
	if v, err := page.Exists(ctx, "a"); err != nil || !v {
		t.Fatalf("Exists: %v, %v", v, err)
	}
}

func TestPageGetAttribute(t *testing.T) {
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		var p struct {
			Name string `json:"name"`
		}
		_ = json.Unmarshal(params, &p)
		if p.Name == "href" {
			return map[string]any{"value": "https://example.com/more"}, nil
		}
		return map[string]any{"value": nil}, nil
	})

	ctx := context.Background()

	v, ok, err := page.GetAttribute(ctx, "a", "href")
	if err != nil || !ok || v != "https://example.com/more" {
		t.Fatalf("GetAttribute(href): %q, %v, %v", v, ok, err)
	}

	v, ok, err = page.GetAttribute(ctx, "a", "data-missing")
	if err != nil || ok || v != "" {
		t.Fatalf("GetAttribute(data-missing): %q, %v, %v", v, ok, err)
	}
}

func TestPageEvaluate(t *testing.T) {
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		var p struct {
			JS       string `json:"code"`
			Function bool   `json:"function"`
		}
		_ = json.Unmarshal(params, &p)
		if method != "eval" || !p.Function {
			return nil, &rpcError{Code: ClassInvalidParams, Message: string(params)}
		}
		switch p.JS {
		case "()=>1+1":
			return 2, nil
		case "()=>document.title":
			return "Example Domain", nil
		}
		return nil, nil
	})

	ctx := context.Background()

	raw, err := page.Evaluate(ctx, "()=>1+1")
	if err != nil || string(raw) != "2" {
		t.Fatalf("Evaluate: %s, %v", raw, err)
	}

	title, err := EvaluateAs[string](ctx, page, "()=>document.title")
	if err != nil || title != "Example Domain" {
		t.Fatalf("EvaluateAs[string]: %q, %v", title, err)
	}

	n, err := EvaluateAs[int](ctx, page, "()=>1+1")
	if err != nil || n != 2 {
		t.Fatalf("EvaluateAs[int]: %d, %v", n, err)
	}
}

func TestPageFetch(t *testing.T) {
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		if method != "fetch" {
			return nil, &rpcError{Code: ClassUnknownMethod, Message: method}
		}
		var request struct {
			URL     string            `json:"url"`
			Method  string            `json:"method"`
			Headers map[string]string `json:"headers"`
			Body    string            `json:"body"`
			MaxBody int               `json:"max_body"`
		}
		if err := json.Unmarshal(params, &request); err != nil {
			t.Fatal(err)
		}
		if request.URL != "https://example.com/api" || request.Method != "POST" || request.Headers["Accept"] != "application/json" || request.Body != `{"ok":true}` || request.MaxBody != maxFetchBytes {
			t.Fatalf("unexpected fetch request: %+v", request)
		}
		return map[string]any{
			"url": "https://example.com/api", "status": 201, "statusText": "Created", "type": "basic", "redirected": false,
			"headers": map[string]string{"content-type": "application/json"}, "body": `{"id":1}`,
			"truncated": false, "bytesRead": 8, "bodyOmitted": nil,
		}, nil
	})

	response, err := page.Fetch(context.Background(), "https://example.com/api", FetchOptions{
		Method: "POST", Headers: map[string]string{"Accept": "application/json"}, Body: `{"ok":true}`,
	})
	if err != nil {
		t.Fatal(err)
	}
	if !response.OK || response.Status != 201 || response.Body != `{"id":1}` {
		t.Fatalf("unexpected fetch response: %+v", response)
	}
}

func TestPageFetchKeepsOpaqueBodiesAndRefusesTruncatedOrBinaryOnes(t *testing.T) {
	replies := []map[string]any{
		{"url": "https://a.test/", "status": 302, "headers": map[string]string{}, "body": "", "truncated": false, "bodyOmitted": "opaque"},
		{"url": "https://a.test/", "status": 200, "headers": map[string]string{}, "body": "x", "truncated": true, "bodyOmitted": nil},
		{"url": "https://a.test/", "status": 200, "headers": map[string]string{}, "body": "", "truncated": false, "bodyOmitted": "binary"},
	}
	var calls atomic.Int32
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		return replies[calls.Add(1)-1], nil
	})
	ctx := context.Background()
	response, err := page.Fetch(ctx, "https://a.test/", FetchOptions{Redirect: "manual"})
	if err != nil || response.Status != 302 || response.OK {
		t.Fatalf("opaque fetch = %+v, %v", response, err)
	}
	for attempt := 0; attempt < 2; attempt++ {
		if _, err := page.Fetch(ctx, "https://a.test/", FetchOptions{}); err == nil {
			t.Fatal("expected a truncated or binary body to fail")
		}
	}
}

func TestPageSolveTurnstileSendsTimeoutAndReturnsReceipt(t *testing.T) {
	var sent map[string]any
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		if method != "captcha.turnstile" {
			return nil, &rpcError{Code: ClassUnknownMethod, Message: method}
		}
		_ = json.Unmarshal(params, &sent)
		return map[string]any{"clicks": 2, "elapsed_ms": 1800, "tab_id": "t"}, nil
	})

	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()
	result, err := page.SolveTurnstile(ctx)
	if err != nil {
		t.Fatal(err)
	}
	if result != (TurnstileResult{Clicks: 2, Elapsed: 1800 * time.Millisecond}) {
		t.Fatalf("result = %#v", result)
	}
	if got, _ := sent["timeout_ms"].(float64); got < 8900 || got > 9000 || sent["pageId"] == nil {
		t.Fatalf("params = %#v", sent)
	}
	long, stop := context.WithTimeout(context.Background(), 10*time.Minute)
	defer stop()
	if _, err := page.SolveTurnstile(long); err != nil || sent["timeout_ms"] != float64(30000) {
		t.Fatalf("SolveTurnstile under a long ctx sent %v, want the 30s default: %v", sent["timeout_ms"], err)
	}
	if _, err := page.SolveTurnstile(long, Timeout(2*time.Minute)); err != nil || sent["timeout_ms"] != float64(120000) {
		t.Fatalf("SolveTurnstile with Timeout(2m) sent %v: %v", sent["timeout_ms"], err)
	}
	for _, timeout := range []time.Duration{0, -time.Second, 3 * time.Minute} {
		if _, err := page.SolveTurnstile(long, Timeout(timeout)); !errors.Is(err, CodeInvalidParams) {
			t.Fatalf("SolveTurnstile with Timeout(%s): %v", timeout, err)
		}
	}
}

func TestPageSolveCaptchaReturnsSolverUserAgent(t *testing.T) {
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		if method != "page.solve_captcha" {
			return nil, &rpcError{Code: ClassUnknownMethod, Message: method}
		}
		var sent struct {
			TimeoutMS int64 `json:"timeoutMs"`
		}
		if err := json.Unmarshal(params, &sent); err != nil || sent.TimeoutMS != 600000 {
			t.Errorf("solve timeoutMs = %d, want the 10 minute default", sent.TimeoutMS)
		}
		return map[string]any{"injection": map[string]any{
			"kind":            "recaptcha",
			"updated_count":   1,
			"solverUserAgent": "Mozilla/5.0 solver",
		}}, nil
	})

	injection, err := page.SolveCaptcha(context.Background(), CaptchaOptions{
		APIKey:     "test-key",
		Mode:       "anti_captcha_proxyless",
		Type:       "recaptcha_v2_enterprise",
		WebsiteURL: "https://example.com/login",
		WebsiteKey: "site-key",
	})
	if err != nil {
		t.Fatal(err)
	}
	if injection.SolverUserAgent != "Mozilla/5.0 solver" {
		t.Fatalf("solver UA = %q", injection.SolverUserAgent)
	}
	if _, err := page.SolveCaptcha(context.Background(), CaptchaOptions{Timeout: 11 * time.Minute}); !errors.Is(err, CodeInvalidParams) {
		t.Fatalf("an 11 minute solve = %v", err)
	}
	if got := requestedServerWait("page.solve_captcha", map[string]any{"timeoutMs": int64(600000)}); got != 10*time.Minute {
		t.Fatalf("server wait = %s", got)
	}
}

func TestPageState(t *testing.T) {
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		switch method {
		case "page.capture_state":
			return map[string]any{"state": map[string]any{
				"cookies": []map[string]any{{
					"name": "session", "value": "secret", "domain": ".example.com", "path": "/", "secure": true, "http_only": true,
				}},
				"localStorage":   map[string]string{"token": "value"},
				"sessionStorage": map[string]string{"tab": "value"},
				"userAgent":      "Mozilla/5.0",
				"url":            "https://example.com/account",
			}}, nil
		case "page.restore_state":
			var p struct {
				State BrowserState `json:"state"`
			}
			if err := json.Unmarshal(params, &p); err != nil {
				return nil, &rpcError{Code: ClassInvalidParams, Message: err.Error()}
			}
			if len(p.State.Cookies) != 1 || !p.State.Cookies[0].HTTPOnly || p.State.URL != "https://example.com/account" {
				return nil, &rpcError{Code: ClassInvalidParams, Message: "invalid state"}
			}
			return map[string]any{}, nil
		}
		return nil, &rpcError{Code: ClassUnknownMethod, Message: method}
	})

	state, err := page.CaptureState(context.Background())
	if err != nil || !state.Cookies[0].HTTPOnly || state.LocalStorage["token"] != "value" {
		t.Fatalf("CaptureState: %#v, %v", state, err)
	}
	if err := page.RestoreState(context.Background(), state); err != nil {
		t.Fatalf("RestoreState: %v", err)
	}
}

func TestSessionCookiePartitionKeyRoundTrip(t *testing.T) {
	var cookie SessionCookie
	raw := `{"name":"chips","value":"1","domain":"embed.test","path":"/","secure":true,"http_only":false,"same_site":"None","expires":null,"partition_key":{"top_level_site":"https://top.test","has_cross_site_ancestor":true}}`
	if err := json.Unmarshal([]byte(raw), &cookie); err != nil {
		t.Fatal(err)
	}
	if cookie.PartitionKey == nil || cookie.PartitionKey.TopLevelSite != "https://top.test" || !cookie.PartitionKey.HasCrossSiteAncestor {
		t.Fatalf("partition key = %#v", cookie.PartitionKey)
	}
	encoded, err := json.Marshal(cookie)
	if err != nil || !strings.Contains(string(encoded), `"partition_key":{"top_level_site":"https://top.test","has_cross_site_ancestor":true}`) {
		t.Fatalf("encoded = %s, %v", encoded, err)
	}
	cookie.PartitionKey = nil
	encoded, err = json.Marshal(cookie)
	if err != nil || strings.Contains(string(encoded), "partition_key") {
		t.Fatalf("unpartitioned encoded = %s, %v", encoded, err)
	}
}

func TestPageScreenshot(t *testing.T) {
	want := []byte("\x89PNGfake-image-bytes")
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		if method != "screenshot" || string(params) != `{"inline":true,"pageId":"P1"}` {
			return nil, &rpcError{Code: ClassInvalidParams, Message: method + " " + string(params)}
		}
		return map[string]any{"dataBase64": base64.StdEncoding.EncodeToString(want)}, nil
	})

	got, err := page.Screenshot(context.Background())
	if err != nil {
		t.Fatalf("Screenshot: %v", err)
	}
	if string(got) != string(want) {
		t.Fatalf("Screenshot bytes mismatch: got %q, want %q", got, want)
	}
}

func TestPageCloseReportsCleanupFailureAsAnError(t *testing.T) {
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		if method != "browser.close_tab" {
			return nil, &rpcError{Code: ClassUnknownMethod, Message: method}
		}
		return map[string]any{"cleanupError": "held input was not released"}, nil
	})
	err := page.Close(context.Background())
	if err == nil || !strings.Contains(err.Error(), "held input was not released") {
		t.Fatalf("Close = %v", err)
	}
}

func TestPageErrorPropagation(t *testing.T) {
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		return nil, &rpcError{Code: ClassElementNotVisible, Message: "not visible"}
	})

	_, err := page.Click(context.Background(), CSS("#hidden"), expectSaved)
	if !errors.Is(err, ClassElementNotVisible) {
		t.Fatalf("expected ElementNotVisible, got %v", err)
	}
}

func TestPageViewportSendsCSSDimensionsAndScaleAndReset(t *testing.T) {
	var sets, resets atomic.Int32
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		switch method {
		case "emulate":
			var request struct {
				PageID  string  `json:"pageId"`
				Width   int     `json:"width"`
				Height  int     `json:"height"`
				Scale   float64 `json:"dpr"`
				Desktop bool    `json:"desktop"`
				Reset   bool    `json:"reset"`
			}
			if err := json.Unmarshal(params, &request); err != nil || request.PageID != "P1" {
				t.Errorf("emulate wire = %s, %v", params, err)
			}
			if request.Reset {
				resets.Add(1)
				if string(params) != `{"pageId":"P1","reset":true}` {
					t.Errorf("reset wire = %s", params)
				}
			} else {
				sets.Add(1)
				if !request.Desktop || request.Width != 640 || request.Height != 360 || request.Scale != 2 {
					t.Errorf("viewport wire = %s", params)
				}
			}
		default:
			return nil, &rpcError{Code: ClassUnknownMethod, Message: method}
		}
		return map[string]any{}, nil
	})
	ctx := callContext(t)
	if err := page.SetViewport(ctx, 640, 360, 2); err != nil {
		t.Fatal(err)
	}
	if err := page.ResetViewport(ctx); err != nil {
		t.Fatal(err)
	}
	if sets.Load() != 1 || resets.Load() != 1 {
		t.Fatalf("viewport dispatches = %d sets, %d resets", sets.Load(), resets.Load())
	}
}

func TestPageViewportValidationPreventsDispatch(t *testing.T) {
	var dispatched atomic.Int32
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		dispatched.Add(1)
		return map[string]any{}, nil
	})
	for _, dimensions := range [][2]int{{0, 360}, {640, 0}, {-1, 360}, {640, -1}} {
		if err := page.SetViewport(callContext(t), dimensions[0], dimensions[1], 1); err == nil {
			t.Fatalf("invalid dimensions accepted: %v", dimensions)
		}
	}
	if maxInt := int(^uint(0) >> 1); int64(maxInt) > math.MaxInt32 {
		if err := page.SetViewport(callContext(t), maxInt, 360, 1); err == nil {
			t.Fatal("oversized width accepted")
		}
		if err := page.SetViewport(callContext(t), 640, maxInt, 1); err == nil {
			t.Fatal("oversized height accepted")
		}
	}
	for _, scale := range []float64{0, -1, math.NaN(), math.Inf(1), math.Inf(-1)} {
		if err := page.SetViewport(callContext(t), 640, 360, scale); err == nil {
			t.Fatalf("invalid scale accepted: %v", scale)
		}
	}
	if dispatched.Load() != 0 {
		t.Fatalf("invalid viewport dispatched %d requests", dispatched.Load())
	}
}

func TestPageViewportRequiresAdvertisedMethods(t *testing.T) {
	info := fakeServerInfo()
	info.Methods = []string{"server.hello", "server.shutdown", "browser.launch"}
	var dispatched atomic.Int32
	b := &Browser{t: newFakeTransport(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		if method == "server.hello" {
			return info, nil
		}
		dispatched.Add(1)
		return map[string]any{}, nil
	})}
	ctx := callContext(t)
	if err := b.hello(ctx); err != nil {
		t.Fatal(err)
	}
	page := b.Page("P1")
	if err := page.SetViewport(ctx, 640, 360, 2); !errors.Is(err, ClassUnknownMethod) {
		t.Fatalf("unadvertised set viewport = %v", err)
	}
	if err := page.ResetViewport(ctx); !errors.Is(err, ClassUnknownMethod) {
		t.Fatalf("unadvertised reset viewport = %v", err)
	}
	if dispatched.Load() != 0 {
		t.Fatalf("unadvertised viewport dispatched %d requests", dispatched.Load())
	}
}

func TestAgentCallsTakeTheirWaitFromContext(t *testing.T) {
	waits := make(chan any, 4)
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		var request map[string]any
		_ = json.Unmarshal(params, &request)
		waits <- request["timeout_ms"]
		return map[string]any{"status": "ok", "operation_id": "op"}, nil
	})
	if _, err := page.AgentObserve(context.Background(), AgentObserveOptions{}); err != nil {
		t.Fatal(err)
	}
	if got := <-waits; got != nil {
		t.Fatalf("an unbounded observation must keep the server default, sent %v", got)
	}
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	if _, err := page.AgentStep(ctx, AgentStepRequest{Action: History{Delta: -1}}); err != nil {
		t.Fatal(err)
	}
	if got, ok := (<-waits).(float64); !ok || got < 4000 || got >= 5000 {
		t.Fatalf("a 5s context must leave the step under 5s, sent %v", got)
	}
	short, cancelShort := context.WithTimeout(context.Background(), 30*time.Millisecond)
	defer cancelShort()
	_, _ = page.AgentObserve(short, AgentObserveOptions{})
	select {
	case got := <-waits:
		if got != float64(50) {
			t.Fatalf("a short context must still send the 50ms minimum, sent %v", got)
		}
	case <-time.After(time.Second):
	}
}
