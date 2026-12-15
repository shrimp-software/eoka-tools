package eoka

import (
	"cmp"
	"context"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"time"
)

// Page is one browser tab. Its methods are safe for concurrent use; actions on
// the same tab run one at a time.
type Page struct {
	id string
	b  *Browser
}

// MouseButton names a mouse button for MouseDown and MouseUp.
type MouseButton string

const (
	// MouseButtonLeft is the primary button.
	MouseButtonLeft MouseButton = "left"
	// MouseButtonMiddle is the wheel button.
	MouseButtonMiddle MouseButton = "middle"
	// MouseButtonRight is the secondary button.
	MouseButtonRight MouseButton = "right"
	// MouseButtonBack is the browser-back side button.
	MouseButtonBack MouseButton = "back"
	// MouseButtonForward is the browser-forward side button.
	MouseButtonForward MouseButton = "forward"
)

// CaptchaOptions configures SolveCaptcha with a third-party solver. APIKey is sent
// only to the solver. An empty Mode is "anti_captcha_proxyless" and an empty
// Type is "recaptcha_v2_enterprise", the only values the server supports.
type CaptchaOptions struct {
	// APIKey is the Anti-Captcha API key.
	APIKey string
	// Mode is the solving service mode (default anti_captcha_proxyless).
	Mode string
	// Type is the challenge type (default recaptcha_v2_enterprise).
	Type string
	// WebsiteURL is the page the challenge is on.
	WebsiteURL string
	// WebsiteKey is the reCAPTCHA site key.
	WebsiteKey string
	// EnterprisePayload is the enterprise payload the site passes to reCAPTCHA.
	EnterprisePayload json.RawMessage
	// APIDomain is the reCAPTCHA domain, such as recaptcha.net, when not google.com.
	APIDomain string
	// Callback is the page function to call with the token.
	Callback string
	// Timeout bounds the solve on the server (default and maximum 10m); a
	// sooner ctx deadline shortens it.
	Timeout time.Duration
}

// CaptchaInjection reports how a captcha token was placed into the page.
type CaptchaInjection struct {
	// Kind says how the token was delivered.
	Kind string `json:"kind"`
	// UpdatedCount counts the response fields that got the token.
	UpdatedCount int `json:"updated_count"`
	// Created reports whether a response field had to be created.
	Created []string `json:"created"`
	// Callbacks are the page callbacks that were called.
	Callbacks []string `json:"callbacks"`
	// Errors are callback failures.
	Errors []string `json:"errors"`
	// SolverUserAgent is the user agent the solver used, when reported.
	SolverUserAgent string `json:"solverUserAgent"`
}

// FetchOptions configures Fetch and FetchBounded, which run fetch in the page
// with its cookies and origin.
type FetchOptions struct {
	// Method is the HTTP method (default GET).
	Method string
	// Headers are extra request headers.
	Headers map[string]string
	// Body is the request body.
	Body string
	// Redirect is follow (default), manual or error.
	Redirect string
}

// FetchResponse is a complete text response from Fetch.
type FetchResponse struct {
	// URL is the final address, after redirects.
	URL string `json:"url"`
	// Status is the HTTP status code.
	Status int `json:"status"`
	// OK reports a 2xx status.
	OK bool `json:"ok"`
	// Headers are the response headers.
	Headers map[string]string `json:"headers"`
	// Body is the whole body text.
	Body string `json:"body"`
}

const maxFetchBytes = 16 * 1024 * 1024

const (
	defaultWaitTimeout   = 30 * time.Second
	defaultShadowTimeout = 10 * time.Second
	maxTurnstileTimeout  = 2 * time.Minute
)

// ID returns the tab's ID.
func (p *Page) ID() string { return p.id }

// Invoke calls any catalog method (the ops.Method* constants) on this page with raw
// parameters, decoding the result into result when it is not nil. Prefer the typed
// methods where one exists.
func (p *Page) Invoke(ctx context.Context, method string, params map[string]any, result any) error {
	return p.call(ctx, method, params, result)
}

func (p *Page) call(ctx context.Context, method string, params map[string]any, result any) error {
	scoped := make(map[string]any, len(params)+1)
	for key, value := range params {
		scoped[key] = value
	}
	scoped["pageId"] = p.id
	return p.b.t.call(ctx, method, scoped, result)
}

// SetViewport emulates a viewport size and device scale factor.
func (p *Page) SetViewport(ctx context.Context, width, height int, scale float64) error {
	if err := validateViewport(width, height); err != nil {
		return err
	}
	if err := validateScale(scale); err != nil {
		return err
	}
	return p.call(ctx, opEmulate, map[string]any{
		"width": width, "height": height, "dpr": scale, "desktop": true,
	}, nil)
}

// ResetViewport clears viewport emulation.
func (p *Page) ResetViewport(ctx context.Context) error {
	return p.call(ctx, opEmulate, map[string]any{"reset": true}, nil)
}

// Goto navigates to url and verifies that the navigation committed.
func (p *Page) Goto(ctx context.Context, url string, options ...ActionOption) (Receipt, error) {
	return p.Do(ctx, Navigate{URL: url}, options...)
}

// Click clicks target and waits until expect, the condition that proves the
// click worked, holds. A nil expect fails with CodeExpectationRequired before
// sending anything.
func (p *Page) Click(ctx context.Context, target Locator, expect *Expectation, options ...ActionOption) (Receipt, error) {
	return p.Do(ctx, Click{Target: target}.Expecting(expect), options...)
}

// DoubleClick double-clicks target. It waits until expect holds; a nil expect fails before sending.
func (p *Page) DoubleClick(ctx context.Context, target Locator, expect *Expectation, options ...ActionOption) (Receipt, error) {
	return p.Do(ctx, Click{Target: target, Double: true}.Expecting(expect), options...)
}

// Hover moves the pointer over target and verifies it is hovered.
func (p *Page) Hover(ctx context.Context, target Locator, options ...ActionOption) (Receipt, error) {
	return p.Do(ctx, Hover{Target: target}, options...)
}

// Fill replaces target's value and verifies the field holds it.
func (p *Page) Fill(ctx context.Context, target Locator, value string, options ...ActionOption) (Receipt, error) {
	return p.Do(ctx, Fill{Target: target, Value: value}, options...)
}

// Type types text into the focused editable target. It waits until expect holds; a nil expect fails before sending.
func (p *Page) Type(ctx context.Context, target Locator, text string, expect *Expectation, options ...ActionOption) (Receipt, error) {
	return p.Do(ctx, Type{Target: target, Text: text}.Expecting(expect), options...)
}

// Select chooses one option of a select element by its value attribute, or by
// its visible text when no option has that value, like the Node SDK's select.
func (p *Page) Select(ctx context.Context, target Locator, value string, options ...ActionOption) (Receipt, error) {
	return p.Do(ctx, Select{Target: target, Values: []string{value}}, options...)
}

// SelectValues chooses options of a multiple select by value.
func (p *Page) SelectValues(ctx context.Context, target Locator, values []string, options ...ActionOption) (Receipt, error) {
	return p.Do(ctx, Select{Target: target, Values: values}, options...)
}

// Upload sets the files of a file input.
func (p *Page) Upload(ctx context.Context, target Locator, files []string, options ...ActionOption) (Receipt, error) {
	return p.Do(ctx, Upload{Target: target, Files: files}, options...)
}

// PressKey presses key in the focused element. It waits until expect holds; a nil expect fails before sending.
func (p *Page) PressKey(ctx context.Context, key string, expect *Expectation, options ...ActionOption) (Receipt, error) {
	return p.Do(ctx, PressKey{Key: key}.Expecting(expect), options...)
}

// Submit submits target's form. It waits until expect holds; a nil expect fails before sending.
func (p *Page) Submit(ctx context.Context, target Locator, expect *Expectation, options ...ActionOption) (Receipt, error) {
	return p.Do(ctx, Submit{Target: target}.Expecting(expect), options...)
}

// Drag drags target by dx, dy pixels. It waits until expect holds; a nil expect fails before sending.
func (p *Page) Drag(ctx context.Context, target Locator, dx, dy float64, expect *Expectation, options ...ActionOption) (Receipt, error) {
	return p.Do(ctx, Drag{Target: target, DX: dx, DY: dy}.Expecting(expect), options...)
}

// Focus focuses target and verifies it has focus.
func (p *Page) Focus(ctx context.Context, target Locator, options ...ActionOption) (Receipt, error) {
	return p.Do(ctx, Focus{Target: target}, options...)
}

// ScrollIntoView scrolls target into the viewport.
func (p *Page) ScrollIntoView(ctx context.Context, target Locator, options ...ActionOption) (Receipt, error) {
	return p.Do(ctx, ScrollIntoView{Target: target}, options...)
}

// Back goes back one history entry and verifies the navigation.
func (p *Page) Back(ctx context.Context, options ...ActionOption) (Receipt, error) {
	return p.Do(ctx, History{Delta: -1}, options...)
}

// Forward goes forward one history entry and verifies the navigation.
func (p *Page) Forward(ctx context.Context, options ...ActionOption) (Receipt, error) {
	return p.Do(ctx, History{Delta: 1}, options...)
}

// Reload reloads the page and verifies the navigation.
func (p *Page) Reload(ctx context.Context, options ...ActionOption) (Receipt, error) {
	return p.Do(ctx, History{Delta: 0}, options...)
}

// Text returns the page's visible text.
func (p *Page) Text(ctx context.Context) (string, error) {
	var text string
	err := p.call(ctx, opText, nil, &text)
	return text, err
}

// Content returns the page's HTML.
func (p *Page) Content(ctx context.Context) (string, error) {
	var html string
	err := p.call(ctx, opContent, nil, &html)
	return html, err
}

// Title returns the document title.
func (p *Page) Title(ctx context.Context) (string, error) {
	info, err := p.info(ctx)
	return info.Title, err
}

// URL returns the page's current URL.
func (p *Page) URL(ctx context.Context) (string, error) {
	info, err := p.info(ctx)
	return info.URL, err
}

type pageInfo struct {
	URL   string `json:"url"`
	Title string `json:"title"`
}

func (p *Page) info(ctx context.Context) (pageInfo, error) {
	var info pageInfo
	err := p.call(ctx, opInfo, nil, &info)
	return info, err
}

// GetText returns the text of the first element matching a CSS selector.
func (p *Page) GetText(ctx context.Context, selector string) (string, error) {
	var text string
	err := p.call(ctx, opGetText, map[string]any{"selector": selector}, &text)
	return text, err
}

// GetAttribute returns an attribute of the first element matching a CSS selector;
// ok is false when the attribute is absent.
func (p *Page) GetAttribute(ctx context.Context, selector, name string) (value string, ok bool, err error) {
	var res struct {
		Value *string `json:"value"`
	}
	if err = p.call(ctx, opGetAttribute, map[string]any{"selector": selector, "name": name}, &res); err != nil {
		return "", false, err
	}
	if res.Value == nil {
		return "", false, nil
	}
	return *res.Value, true, nil
}

// Exists reports whether a CSS selector matches an element.
func (p *Page) Exists(ctx context.Context, selector string) (bool, error) {
	var res struct {
		Exists bool `json:"exists"`
	}
	err := p.call(ctx, opExists, map[string]any{"selector": selector}, &res)
	return res.Exists, err
}

// WaitFor waits until a CSS selector matches an element. Like every wait it
// runs for its Timeout (default 30s), ending sooner when ctx's deadline comes
// first.
func (p *Page) WaitFor(ctx context.Context, selector string, options ...WaitOption) error {
	return p.wait(ctx, map[string]any{"selector": selector, "state": "attached"}, options)
}

// WaitForVisible waits until target matches a visible element.
func (p *Page) WaitForVisible(ctx context.Context, target Locator, options ...WaitOption) error {
	return p.WaitUntil(ctx, ExpectVisible(target), options...)
}

// WaitUntil waits until expect holds on the page. A nil expect fails with
// CodeInvalidParams before sending.
func (p *Page) WaitUntil(ctx context.Context, expect *Expectation, options ...WaitOption) error {
	if expect == nil {
		return invalidArgument("WaitUntil needs an expectation")
	}
	return p.wait(ctx, map[string]any{"expect": expect}, options)
}

// WaitForText waits until the page shows text.
func (p *Page) WaitForText(ctx context.Context, text string, options ...WaitOption) error {
	return p.wait(ctx, map[string]any{"text": text}, options)
}

func (p *Page) wait(ctx context.Context, condition map[string]any, options []WaitOption) error {
	budget, err := waitBudget(ctx, options, defaultWaitTimeout, maxOperationWait)
	if err != nil {
		return err
	}
	condition["timeout"] = max(1, budget.Milliseconds())
	return p.call(ctx, opWait, condition, nil)
}

const maxCaptchaSolve = 10 * time.Minute

func serverWait(ctx context.Context, budget time.Duration) time.Duration {
	deadline, ok := ctx.Deadline()
	if !ok {
		return budget
	}
	remaining := time.Until(deadline)
	return min(budget, max(time.Millisecond, remaining-min(time.Second, remaining/10)))
}

// Evaluate calls a JavaScript function source, such as "(a, b) => a + b", with
// JSON-encoded arguments, awaits it, and returns its JSON result.
func (p *Page) Evaluate(ctx context.Context, function string, arguments ...any) (json.RawMessage, error) {
	var result json.RawMessage
	err := p.call(ctx, opEval, functionCall(function, arguments), &result)
	return result, err
}

// EvaluateAs is Evaluate with the result decoded into T.
func EvaluateAs[T any](ctx context.Context, page *Page, function string, arguments ...any) (T, error) {
	var out T
	raw, err := page.Evaluate(ctx, function, arguments...)
	if err != nil {
		return out, err
	}
	if len(raw) == 0 || string(raw) == "null" {
		return out, nil
	}
	if err := json.Unmarshal(raw, &out); err != nil {
		return out, &Error{Class: ClassEvaluation, Message: "decoding the evaluate result: " + err.Error(), Detail: &ErrorDetail{Code: CodeDecodeFailed}, cause: err}
	}
	return out, nil
}

// Execute is Evaluate without a result.
func (p *Page) Execute(ctx context.Context, function string, arguments ...any) error {
	return p.call(ctx, opExec, functionCall(function, arguments), nil)
}

func functionCall(function string, arguments []any) map[string]any {
	return map[string]any{"code": function, "function": true, "arguments": append([]any{}, arguments...)}
}

// Fetch runs fetch(url) inside the page and returns the whole text response,
// up to 16 MiB. Use FetchBounded for large or untrusted responses.
func (p *Page) Fetch(ctx context.Context, url string, options FetchOptions) (FetchResponse, error) {
	params := fetchParams(url, options)
	params["max_body"] = maxFetchBytes
	var response struct {
		URL         string            `json:"url"`
		Status      int               `json:"status"`
		Headers     map[string]string `json:"headers"`
		Body        string            `json:"body"`
		Truncated   bool              `json:"truncated"`
		BodyOmitted *string           `json:"bodyOmitted"`
	}
	if err := p.call(ctx, opFetch, params, &response); err != nil {
		return FetchResponse{}, err
	}
	if response.Truncated {
		return FetchResponse{}, codedError(CodeFetchBodyTruncated, fmt.Sprintf("the fetch response body exceeds %d bytes", maxFetchBytes))
	}
	if response.BodyOmitted != nil && *response.BodyOmitted == "binary" {
		return FetchResponse{}, codedError(CodeFetchBinaryBody, "the fetch response body is binary and was omitted")
	}
	return FetchResponse{
		URL:     response.URL,
		Status:  response.Status,
		OK:      response.Status >= 200 && response.Status < 300,
		Headers: response.Headers,
		Body:    response.Body,
	}, nil
}

// TurnstileResult reports how a Turnstile challenge was solved.
type TurnstileResult struct {
	// Clicks is how many times the checkbox was clicked.
	Clicks int
	// Elapsed is how long solving took.
	Elapsed time.Duration
}

// SolveTurnstile clicks through a Cloudflare Turnstile challenge on the page
// for its Timeout (default 30s, at most 120s), ending sooner when ctx's
// deadline comes first.
func (p *Page) SolveTurnstile(ctx context.Context, options ...WaitOption) (TurnstileResult, error) {
	budget, err := waitBudget(ctx, options, defaultWaitTimeout, maxTurnstileTimeout)
	if err != nil {
		return TurnstileResult{}, err
	}
	params := map[string]any{"timeout_ms": budget.Milliseconds()}
	var solved struct {
		Clicks    int   `json:"clicks"`
		ElapsedMs int64 `json:"elapsed_ms"`
	}
	err = p.call(ctx, opCaptchaTurnstile, params, &solved)
	return TurnstileResult{Clicks: solved.Clicks, Elapsed: time.Duration(solved.ElapsedMs) * time.Millisecond}, err
}

// SolveCaptcha solves a captcha with a third-party service and injects the token.
// The solve can take minutes: it runs for options.Timeout (default 10m) on the
// server, and the SDK waits 10s longer for the answer.
func (p *Page) SolveCaptcha(ctx context.Context, options CaptchaOptions) (CaptchaInjection, error) {
	if options.Timeout < 0 || options.Timeout > maxCaptchaSolve {
		return CaptchaInjection{}, invalidArgument("CaptchaOptions.Timeout must be between 0 (the default) and %s, got %s", maxCaptchaSolve, options.Timeout)
	}
	if options.Mode == "" {
		options.Mode = "anti_captcha_proxyless"
	}
	if options.Type == "" {
		options.Type = "recaptcha_v2_enterprise"
	}
	params := map[string]any{
		"apiKey":      options.APIKey,
		"captchaMode": options.Mode,
		"captchaType": options.Type,
		"websiteURL":  options.WebsiteURL,
		"websiteKey":  options.WebsiteKey,
		"timeoutMs":   serverWait(ctx, cmp.Or(options.Timeout, maxCaptchaSolve)).Milliseconds(),
	}
	if len(options.EnterprisePayload) != 0 {
		var payload any
		if err := json.Unmarshal(options.EnterprisePayload, &payload); err != nil {
			return CaptchaInjection{}, &notSent{sdkError(CodeInvalidParams.Class(), CodeInvalidParams, err, "EnterprisePayload is not valid JSON")}
		}
		params["enterprisePayload"] = payload
	}
	if options.APIDomain != "" {
		params["apiDomain"] = options.APIDomain
	}
	if options.Callback != "" {
		params["callback"] = options.Callback
	}
	var result struct {
		Injection CaptchaInjection `json:"injection"`
	}
	err := p.call(ctx, "page.solve_captcha", params, &result)
	return result.Injection, err
}

// CaptureState captures cookies, storage, user agent and URL, for RestoreState.
func (p *Page) CaptureState(ctx context.Context) (BrowserState, error) {
	var res struct {
		State BrowserState `json:"state"`
	}
	err := p.call(ctx, "page.capture_state", nil, &res)
	return res.State, err
}

// RestoreState restores a state from CaptureState.
func (p *Page) RestoreState(ctx context.Context, state BrowserState) error {
	return p.call(ctx, "page.restore_state", map[string]any{"state": state}, nil)
}

// Screenshot captures the viewport as PNG.
func (p *Page) Screenshot(ctx context.Context) ([]byte, error) {
	var res struct {
		DataBase64 string `json:"dataBase64"`
	}
	if err := p.call(ctx, opScreenshot, map[string]any{"inline": true}, &res); err != nil {
		return nil, err
	}
	data, err := base64.StdEncoding.DecodeString(res.DataBase64)
	if err != nil {
		return nil, sdkError(ClassProtocol, CodeDecodeFailed, err, "decoding screenshot data")
	}
	return data, nil
}

// MouseDown presses button (MouseButtonLeft when empty) at x, y. It is a raw
// input primitive with no verification.
func (p *Page) MouseDown(ctx context.Context, x, y float64, button MouseButton) error {
	return p.call(ctx, opMouseDown, map[string]any{"x": x, "y": y, "button": orLeft(button)}, nil)
}

// MouseMove moves the pointer to x, y.
func (p *Page) MouseMove(ctx context.Context, x, y float64) error {
	return p.call(ctx, opMouseMove, map[string]any{"x": x, "y": y}, nil)
}

// MouseUp releases button (MouseButtonLeft when empty) at x, y.
func (p *Page) MouseUp(ctx context.Context, x, y float64, button MouseButton) error {
	return p.call(ctx, opMouseUp, map[string]any{"x": x, "y": y, "button": orLeft(button)}, nil)
}

func orLeft(button MouseButton) MouseButton {
	if button == "" {
		return MouseButtonLeft
	}
	return button
}

// KeyDown presses key without releasing it.
func (p *Page) KeyDown(ctx context.Context, key string) error {
	return p.call(ctx, opKeyDown, map[string]any{"key": key}, nil)
}

// KeyUp releases key.
func (p *Page) KeyUp(ctx context.Context, key string) error {
	return p.call(ctx, opKeyUp, map[string]any{"key": key}, nil)
}

// ReleaseAllInputs releases every key and button this page holds down.
func (p *Page) ReleaseAllInputs(ctx context.Context) error {
	return p.call(ctx, opReleaseAllInputs, nil, nil)
}

// Close closes the tab.
func (p *Page) Close(ctx context.Context) error {
	return p.b.CloseTab(ctx, p.id)
}

// EvaluateRaw evaluates a JavaScript expression given as source text
// and returns its JSON result. Prefer Evaluate, which passes arguments as JSON.
func (p *Page) EvaluateRaw(ctx context.Context, js string) (json.RawMessage, error) {
	var result json.RawMessage
	err := p.call(ctx, opEval, map[string]any{"code": js, "raw": true, "json": true}, &result)
	return result, err
}

// ExecuteRaw is EvaluateRaw without a result.
func (p *Page) ExecuteRaw(ctx context.Context, js string) error {
	return p.call(ctx, opExec, map[string]any{"code": js, "raw": true}, nil)
}

// BoundedFetchResponse is a Fetch response whose body was capped; Truncated says
// whether bytes were dropped.
type BoundedFetchResponse struct {
	// URL is the final address, after redirects.
	URL string `json:"url"`
	// Status is the HTTP status code.
	Status int `json:"status"`
	// StatusText is the HTTP status text.
	StatusText string `json:"statusText"`
	// Type is the fetch response type, such as basic or opaqueredirect.
	Type string `json:"type"`
	// Redirected reports whether a redirect was followed.
	Redirected bool `json:"redirected"`
	// Headers are the response headers.
	Headers map[string]string `json:"headers"`
	// Body is the body text, up to the byte limit.
	Body string `json:"body"`
	// Truncated reports whether the body was cut at the limit.
	Truncated bool `json:"truncated"`
	// BytesRead counts the body bytes read.
	BytesRead int `json:"bytesRead"`
	// BodyOmitted is "binary" when a binary body was left out.
	BodyOmitted *string `json:"bodyOmitted"`
}

// FetchBounded is Fetch with the body capped at maxBytes (up to 16 MiB); 0
// returns status and headers only. Node's fetchBounded reads 8192 bytes when
// maxBytes is unset; pass 8192 here for the same result.
func (p *Page) FetchBounded(ctx context.Context, url string, options FetchOptions, maxBytes int) (BoundedFetchResponse, error) {
	var response BoundedFetchResponse
	if maxBytes < 0 || maxBytes > maxFetchBytes {
		return response, invalidArgument("fetch maxBytes must be between 0 and %d", maxFetchBytes)
	}
	params := fetchParams(url, options)
	params["max_body"] = maxBytes
	err := p.call(ctx, opFetch, params, &response)
	return response, err
}

func fetchParams(url string, options FetchOptions) map[string]any {
	params := map[string]any{"url": url}
	if options.Method != "" {
		params["method"] = options.Method
	}
	if len(options.Headers) != 0 {
		params["headers"] = options.Headers
	}
	if options.Body != "" {
		params["body"] = options.Body
	}
	if options.Redirect != "" {
		params["redirect"] = options.Redirect
	}
	return params
}

// FrameInfo is one frame of a page, from Page.Frames.
type FrameInfo struct {
	// ID is the frame ID, for Locator.InFrame and ClickShadowOptions.FrameID.
	ID string `json:"id"`
	// URL is the frame's URL.
	URL string `json:"url"`
	// Name is the frame's name attribute, empty when it has none.
	Name string `json:"name,omitempty"`
}

// Frames lists every frame of the page, cross-origin iframes included.
func (p *Page) Frames(ctx context.Context) ([]FrameInfo, error) {
	var frames []FrameInfo
	err := p.call(ctx, opFrames, map[string]any{}, &frames)
	return frames, err
}

// ClickShadowOptions narrows and bounds Page.ClickShadow.
type ClickShadowOptions struct {
	// FrameID searches only this frame (from Page.Frames); empty searches the
	// main frame.
	FrameID string
	// Timeout bounds the search for the selector (default 10s). A sooner ctx
	// deadline shortens it; a negative Timeout fails with CodeInvalidParams.
	Timeout time.Duration
}

// ShadowClick says where Page.ClickShadow clicked, in viewport coordinates.
type ShadowClick struct {
	// FrameID is the frame the element was found in.
	FrameID string `json:"frame_id"`
	// Selector is the selector that matched.
	Selector string `json:"selector"`
	// X is the click's viewport x coordinate.
	X float64 `json:"x"`
	// Y is the click's viewport y coordinate.
	Y float64 `json:"y"`
}

// ClickShadow clicks the first match of a CSS selector searched through every
// shadow root, closed ones included, with human movement. It is a primitive:
// nothing verifies what the click did.
func (p *Page) ClickShadow(ctx context.Context, selector string, options ClickShadowOptions) (ShadowClick, error) {
	var click ShadowClick
	if options.Timeout < 0 {
		return click, invalidArgument("ClickShadowOptions.Timeout must not be negative, got %s", options.Timeout)
	}
	params := map[string]any{"selector": selector, "timeout_ms": serverWait(ctx, cmp.Or(options.Timeout, defaultShadowTimeout)).Milliseconds()}
	if options.FrameID != "" {
		params["frame_id"] = options.FrameID
	}
	err := p.call(ctx, opClickShadow, params, &click)
	return click, err
}

// ReadOptions narrows Page.Read. The zero value reads the main content with
// links, up to 40000 characters.
type ReadOptions struct {
	// Selector reads only the first element matching this CSS selector,
	// searched in the page and its iframes.
	Selector string
	// Full reads the whole page, navigation, headers, footers and sidebars
	// included.
	Full bool
	// NoLinks prints links as plain text without their URLs.
	NoLinks bool
	// Images includes images as ![alt](src).
	Images bool
	// MaxChars is the most characters of markdown to return (default 40000).
	MaxChars int
	// Offset continues from this character, as PageRead.NextOffset reported.
	Offset int
}

// PageRead is the page's main content as markdown, from Page.Read.
type PageRead struct {
	// Text is compact markdown: headings, paragraphs, lists, tables and links.
	Text string `json:"text"`
	// URL is the page URL.
	URL string `json:"url"`
	// Title is the document title.
	Title string `json:"title"`
	// Truncated reports that MaxChars or the read's time budget cut the content.
	Truncated bool `json:"truncated"`
	// NextOffset is the Offset that reads the rest, when MaxChars cut the content.
	NextOffset *int `json:"next_offset,omitempty"`
}

// Read returns the page's main content as compact markdown, iframes and
// shadow DOM included. It is the cheapest way to read an article, docs or
// a results page.
func (p *Page) Read(ctx context.Context, opts ReadOptions) (PageRead, error) {
	params := map[string]any{}
	if opts.Selector != "" {
		params["selector"] = opts.Selector
	}
	if opts.Full {
		params["full"] = true
	}
	if opts.NoLinks {
		params["no_links"] = true
	}
	if opts.Images {
		params["images"] = true
	}
	if opts.MaxChars != 0 {
		params["max_chars"] = opts.MaxChars
	}
	if opts.Offset != 0 {
		params["offset"] = opts.Offset
	}
	var read PageRead
	err := p.call(ctx, opRead, params, &read)
	return read, err
}

// ExtractOptions narrows Page.Extract. The zero value returns up to five
// groups of up to 50 rows from the main content.
type ExtractOptions struct {
	// Selector extracts only inside the first element matching this CSS
	// selector, such as an ExtractedGroup.Selector.
	Selector string
	// Schema is a JSON Schema to fill by rules: an array of objects maps
	// columns to properties by name, an object maps labelled fields and JSON-LD.
	Schema map[string]any
	// Full includes lists and tables inside navigation, headers, footers and
	// sidebars.
	Full bool
	// Images adds image URL columns to lists.
	Images bool
	// MaxGroups is the most tables and lists to return, largest first (default 5).
	MaxGroups int
	// MaxRows is the most rows per table or list (default 50).
	MaxRows int
}

// ExtractedGroup is one table or repeated list, from Page.Extract.
type ExtractedGroup struct {
	// Kind is "table", "list", or "state" for records from the page's embedded
	// data (Next.js, Nuxt, Apollo or Redux state).
	Kind string `json:"kind"`
	// Name is the table caption, label or nearest heading, if any.
	Name string `json:"name,omitempty"`
	// Selector is a CSS selector for the group, to narrow the next Extract;
	// empty for state records that match no list on the page.
	Selector string `json:"selector"`
	// Frame is the iframe URL when the group is inside an iframe.
	Frame string `json:"frame,omitempty"`
	// Count is how many rows the group has before MaxRows.
	Count int `json:"count"`
	// Columns names each column; link targets are <name>_url (tables:
	// "<header> url").
	Columns []string `json:"columns"`
	// Rows holds cell text in column order.
	Rows [][]string `json:"rows"`
}

// PageExtract holds a page's tables, lists, fields and structured data, from
// Page.Extract.
type PageExtract struct {
	// URL is the page URL.
	URL string `json:"url"`
	// Groups are tables and repeated lists or cards, in document order.
	Groups []ExtractedGroup `json:"groups,omitempty"`
	// Fields are labelled values from definition lists and two-column
	// key/value tables.
	Fields map[string]string `json:"fields,omitempty"`
	// Structured holds the page's JSON-LD entries, navigation types left out,
	// and the main record of its embedded data.
	Structured []json.RawMessage `json:"structured,omitempty"`
	// Data is the filled Schema, when one was given.
	Data json.RawMessage `json:"data,omitempty"`
	// Missing lists Schema properties that no column or field matched; fill
	// them from Groups yourself.
	Missing []string `json:"missing,omitempty"`
	// Truncated reports that MaxGroups, MaxRows or the time budget cut the result.
	Truncated bool `json:"truncated"`
}

// Extract returns the page's tables, repeated lists and cards as rows, with
// labelled fields and JSON-LD, without a model. A Schema is filled from them
// by matching property names to columns and fields.
func (p *Page) Extract(ctx context.Context, opts ExtractOptions) (PageExtract, error) {
	params := map[string]any{}
	if opts.Selector != "" {
		params["selector"] = opts.Selector
	}
	if opts.Schema != nil {
		params["schema"] = opts.Schema
	}
	if opts.Full {
		params["full"] = true
	}
	if opts.Images {
		params["images"] = true
	}
	if opts.MaxGroups != 0 {
		params["max_groups"] = opts.MaxGroups
	}
	if opts.MaxRows != 0 {
		params["max_rows"] = opts.MaxRows
	}
	var extracted PageExtract
	err := p.call(ctx, opExtract, params, &extracted)
	return extracted, err
}
