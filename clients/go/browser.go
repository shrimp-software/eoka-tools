package eoka

import (
	"context"
	"errors"
	"fmt"
	"io"
	"math"
	"net"
	"net/url"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"sync"
	"time"
)

const closeTimeout = 45 * time.Second

// ErrServerBinaryNotFound is returned when no eoka-server binary is configured,
// on PATH, or downloadable (WithNoAutoDownload).
var ErrServerBinaryNotFound error = codedError(CodeLaunchFailed, "eoka-server binary not found (set EOKA_SERVER_BIN, pass eoka.WithServerPath, or add eoka-server to PATH)")

// Browser is a running eoka-server session driving one Chrome. Create it with
// Launch or Connect and release it with Close. It is safe for concurrent use.
type Browser struct {
	cmd         *exec.Cmd
	t           *transport
	info        ServerInfo
	session     BrowserSessionInfo
	processDone chan struct{}
	processErr  error
	closeOnce   sync.Once
	closeDone   chan struct{}
	closeErr    error
	cleanupMu   sync.Mutex
	cleanups    []chan struct{}
	cleanupErrs []error
}

// TabInfo describes one open tab.
type TabInfo struct {
	// ID is the tab's ID, for Browser.Page.
	ID string `json:"id"`
	// Title is the tab's document title.
	Title string `json:"title"`
	// URL is the tab's address.
	URL string `json:"url"`
	// Unresponsive reports that the tab has not answered since this connection
	// found it: a busy script, an open dialog or a crash. Using it waits for
	// it, then fails with [CodeUnresponsive]. A tab that freezes later is not
	// marked.
	Unresponsive bool `json:"unresponsive,omitempty"`
}

type options struct {
	headless             bool
	userAgent            string
	timezone             string
	viewportWidth        int
	viewportHeight       int
	proxy                string
	userDataDir          string
	serverPath           string
	stderr               io.Writer
	noAutoDownload       bool
	executablePath       string
	executablePathSet    bool
	runtimeDir           string
	runtimeDirSet        bool
	sandbox              bool
	deviceScaleFactor    float64
	deviceScaleFactorSet bool
	viewportSet          bool
	autoSolveCloudflare  bool
	cloudflareInterval   time.Duration
	cloudflareTimeout    time.Duration
	defaultTimeout       time.Duration
	invalid              error
}

// BrowserOwnership says whether Close also ends Chrome.
type BrowserOwnership string

const (
	// BrowserOwnershipOwned means eoka launched Chrome and Close stops it.
	BrowserOwnershipOwned BrowserOwnership = "owned"
	// BrowserOwnershipBorrowed means Chrome was connected to and outlives Close.
	BrowserOwnershipBorrowed BrowserOwnership = "borrowed"
)

// BrowserSessionInfo describes the Chrome behind a Browser.
type BrowserSessionInfo struct {
	// Ownership is owned when eoka started Chrome (Close stops it), borrowed when it attached.
	Ownership BrowserOwnership `json:"ownership"`
	// BrowserVersion is Chrome's version string.
	BrowserVersion string `json:"browserVersion"`
}

// SessionInfo reports who owns Chrome and its version.
func (b *Browser) SessionInfo() BrowserSessionInfo {
	return b.session
}

// LaunchOption configures Launch. Every ConnectOption is also a LaunchOption.
type LaunchOption interface {
	applyLaunch(*options)
}

// ConnectOption configures Connect or Launch. Options that only make sense for a
// Chrome eoka starts are LaunchOption only, so passing them to Connect does not compile.
type ConnectOption interface {
	LaunchOption
	applyConnect(*options)
}

type launchOption func(*options)

func (f launchOption) applyLaunch(o *options) { f(o) }

type sessionOption func(*options)

func (f sessionOption) applyLaunch(o *options)  { f(o) }
func (f sessionOption) applyConnect(o *options) { f(o) }

// WithHeadless runs Chrome without a window. It is the default.
func WithHeadless(headless bool) LaunchOption {
	return launchOption(func(o *options) {
		o.headless = headless
	})
}

// WithUserAgent overrides the user agent.
func WithUserAgent(userAgent string) LaunchOption {
	return launchOption(func(o *options) {
		o.userAgent = userAgent
	})
}

// WithTimezone sets the IANA timezone, such as "Europe/Paris".
func WithTimezone(timezone string) LaunchOption {
	return launchOption(func(o *options) {
		o.timezone = timezone
	})
}

// WithViewport sets the window's content size in CSS pixels.
func WithViewport(width, height int) LaunchOption {
	return launchOption(func(o *options) {
		o.viewportWidth = width
		o.viewportHeight = height
		o.viewportSet = true
	})
}

// WithProxy routes traffic through a proxy URL, with optional credentials.
func WithProxy(proxyURL string) LaunchOption {
	return launchOption(func(o *options) {
		o.proxy = proxyURL
	})
}

// WithUserDataDir uses a durable Chrome profile directory, keeping cookies and identity.
func WithUserDataDir(path string) LaunchOption {
	return launchOption(func(o *options) {
		o.userDataDir = path
	})
}

// WithExecutablePath uses this Chrome binary instead of discovering one. Without
// it, Launch uses EOKA_CHROME_PATH when set, as the Node SDK does.
func WithExecutablePath(path string) LaunchOption {
	return launchOption(func(o *options) {
		o.executablePath = path
		o.executablePathSet = true
	})
}

// WithRuntimeDir sets where eoka keeps temporary profiles and runtime files.
func WithRuntimeDir(path string) LaunchOption {
	return launchOption(func(o *options) {
		o.runtimeDir = path
		o.runtimeDirSet = true
	})
}

// WithSandbox turns Chrome's sandbox on (default) or off. Turn it off only where
// the container cannot provide it.
func WithSandbox(enabled bool) LaunchOption {
	return launchOption(func(o *options) {
		o.sandbox = enabled
	})
}

// WithDeviceScaleFactor sets the device pixel ratio.
func WithDeviceScaleFactor(scale float64) LaunchOption {
	return launchOption(func(o *options) {
		o.deviceScaleFactor = scale
		o.deviceScaleFactorSet = true
	})
}

// WithVisible shows the Chrome window; it is WithHeadless(false).
func WithVisible() LaunchOption {
	return WithHeadless(false)
}

// WithAutoSolveCloudflare watches every page for a Cloudflare Turnstile challenge
// and solves it, polling every interval for up to timeout. Zero values keep the defaults.
func WithAutoSolveCloudflare(interval, timeout time.Duration) ConnectOption {
	return sessionOption(func(o *options) {
		o.autoSolveCloudflare = true
		o.cloudflareInterval = interval
		o.cloudflareTimeout = timeout
	})
}

func (o options) addCloudflareParams(params map[string]any) error {
	if !o.autoSolveCloudflare {
		return nil
	}
	cloudflare := map[string]any{}
	if o.cloudflareInterval != 0 {
		if o.cloudflareInterval < 100*time.Millisecond || o.cloudflareInterval > time.Minute {
			return invalidArgument("Cloudflare poll interval must be between 100ms and 60s")
		}
		cloudflare["intervalMs"] = o.cloudflareInterval.Milliseconds()
	}
	if o.cloudflareTimeout != 0 {
		if err := validateTurnstileTimeout(o.cloudflareTimeout); err != nil {
			return err
		}
		cloudflare["timeoutMs"] = o.cloudflareTimeout.Milliseconds()
	}
	params["autoSolveCloudflare"] = cloudflare
	return nil
}

func validateTurnstileTimeout(timeout time.Duration) error {
	if timeout < time.Millisecond || timeout > 2*time.Minute {
		return invalidArgument("Turnstile timeout must be between 1ms and 120s")
	}
	return nil
}

// WithDefaultTimeout bounds calls whose context has no deadline. The default is
// 120s. A duration <= 0 makes Launch or Connect fail with CodeInvalidParams;
// use WithoutDefaultTimeout to turn the default off.
func WithDefaultTimeout(timeout time.Duration) ConnectOption {
	return sessionOption(func(o *options) {
		if timeout <= 0 {
			o.invalid = invalidArgument("WithDefaultTimeout must be positive, got %s; use WithoutDefaultTimeout to turn the default off", timeout)
			return
		}
		o.defaultTimeout = timeout
	})
}

// WithoutDefaultTimeout leaves calls whose context has no deadline unbounded.
func WithoutDefaultTimeout() ConnectOption {
	return sessionOption(func(o *options) { o.defaultTimeout = 0 })
}

// WithServerPath uses this eoka-server binary instead of EOKA_SERVER_BIN, PATH or a download.
func WithServerPath(path string) ConnectOption {
	return sessionOption(func(o *options) { o.serverPath = path })
}

// WithStderr receives eoka-server's log output. It is discarded by default.
func WithStderr(w io.Writer) ConnectOption {
	return sessionOption(func(o *options) { o.stderr = w })
}

// WithNoAutoDownload never downloads eoka-server; without a configured or PATH
// binary, Launch fails with ErrServerBinaryNotFound.
func WithNoAutoDownload() ConnectOption {
	return sessionOption(func(o *options) { o.noAutoDownload = true })
}

type serverSource int

const (
	serverConfigured serverSource = iota
	serverOnPath
	serverDownloaded
)

func resolveServerPath(ctx context.Context, explicit string, allowDownload bool) (path string, source serverSource, err error) {
	if explicit != "" {
		return explicit, serverConfigured, nil
	}
	if p := os.Getenv("EOKA_SERVER_BIN"); p != "" {
		return p, serverConfigured, nil
	}
	if p, err := exec.LookPath("eoka-server"); err == nil {
		return p, serverOnPath, nil
	}
	if !allowDownload {
		return "", serverConfigured, ErrServerBinaryNotFound
	}
	path, err = ensureServerBinary(ctx)
	return path, serverDownloaded, err
}

// Launch starts eoka-server and a new Chrome. The server binary comes from
// WithServerPath, EOKA_SERVER_BIN, PATH, or a verified download of the pinned
// release, in that order. Close the Browser when done.
func Launch(ctx context.Context, opts ...LaunchOption) (*Browser, error) {
	o := options{headless: true, sandbox: true, stderr: io.Discard, defaultTimeout: defaultCallTimeout}
	for _, opt := range opts {
		if opt != nil {
			opt.applyLaunch(&o)
		}
	}
	o.chromeFromEnvironment()
	launchParams, err := o.launchParams()
	if err != nil {
		return nil, err
	}
	return startBrowser(ctx, o, "browser.launch", launchParams)
}

// Connect starts eoka-server attached to a running Chrome at a
// ws://host:port/devtools/browser/<id> endpoint. Close leaves that Chrome running.
func Connect(ctx context.Context, wsEndpoint string, opts ...ConnectOption) (*Browser, error) {
	o := options{headless: true, stderr: io.Discard, defaultTimeout: defaultCallTimeout}
	for _, opt := range opts {
		if opt != nil {
			opt.applyConnect(&o)
		}
	}
	endpoint, err := url.Parse(wsEndpoint)
	if err != nil || endpoint.Scheme != "ws" || endpoint.Hostname() == "" || endpoint.User != nil || endpoint.RawQuery != "" || endpoint.ForceQuery || endpoint.Fragment != "" || !strings.HasPrefix(endpoint.Path, "/devtools/browser/") || strings.TrimPrefix(endpoint.Path, "/devtools/browser/") == "" || strings.Contains(strings.TrimPrefix(endpoint.Path, "/devtools/browser/"), "/") {
		return nil, invalidArgument("Connect requires a ws:// browser DevTools endpoint; wss:// is not supported")
	}
	params := map[string]any{"wsEndpoint": wsEndpoint}
	if err := o.addCloudflareParams(params); err != nil {
		return nil, err
	}
	return startBrowser(ctx, o, "browser.connect", params)
}

func startBrowser(ctx context.Context, o options, method string, params map[string]any) (*Browser, error) {
	if o.invalid != nil {
		return nil, o.invalid
	}
	binPath, source, err := resolveServerPath(ctx, o.serverPath, !o.noAutoDownload)
	if err != nil {
		return nil, err
	}

	cmd := exec.Command(binPath)
	ownProcessGroup(cmd)
	cmd.Stderr = o.stderr
	cmd.WaitDelay = time.Second

	stdin, err := cmd.StdinPipe()
	if err != nil {
		return nil, launchError(err, "creating stdin pipe")
	}
	stdout, err := cmd.StdoutPipe()
	if err != nil {
		_ = stdin.Close()
		return nil, launchError(err, "creating stdout pipe")
	}

	if err := cmd.Start(); err != nil {
		_ = stdin.Close()
		_ = stdout.Close()
		return nil, launchError(err, "starting %s", binPath)
	}

	t := newTransport(stdin, stdout)
	t.defaultTimeout = o.defaultTimeout
	go t.readLoop()

	b := &Browser{cmd: cmd, t: t, processDone: make(chan struct{}), closeDone: make(chan struct{})}

	if err := b.hello(ctx, method); err != nil {
		return nil, b.abandon(err)
	}
	if source != serverConfigured && b.info.ServerVersion != serverReleaseVersion {
		remedy := "delete it so the next launch downloads it again"
		if source == serverOnPath {
			remedy = "install the matching release on PATH, or choose a binary with WithServerPath or EOKA_SERVER_BIN"
		}
		return nil, b.abandon(codedError(CodeProtocolMismatch, fmt.Sprintf("the eoka-server at %s reports version %s, not the pinned %s; %s", binPath, b.info.ServerVersion, serverReleaseVersion, remedy)))
	}
	if _, ok := params["autoSolveCloudflare"]; ok {
		if err := t.requireCapability("cloudflareAutoSolve"); err != nil {
			return nil, b.abandon(err)
		}
	}
	if err := t.call(ctx, method, params, &b.session); err != nil {
		return nil, b.abandon(err)
	}
	if (b.session.Ownership != BrowserOwnershipOwned && b.session.Ownership != BrowserOwnershipBorrowed) || strings.TrimSpace(b.session.BrowserVersion) == "" || (method == "browser.connect" && b.session.Ownership != BrowserOwnershipBorrowed) {
		return nil, b.abandon(codedError(CodeProtocolMismatch, "invalid browser session ownership or browserVersion"))
	}

	return b, nil
}

func (b *Browser) abandon(err error) error {
	if cleanup := b.Close(context.Background()); errors.Is(cleanup, CodeCleanupUncertain) {
		return errors.Join(err, cleanup)
	}
	return err
}

func (o *options) chromeFromEnvironment() {
	if path := os.Getenv("EOKA_CHROME_PATH"); !o.executablePathSet && path != "" {
		o.executablePath = path
		o.executablePathSet = true
	}
}

func (o options) launchParams() (map[string]any, error) {
	params := map[string]any{"headless": o.headless, "sandbox": o.sandbox}
	if err := o.addCloudflareParams(params); err != nil {
		return nil, err
	}
	if o.executablePathSet || o.executablePath != "" {
		if !filepath.IsAbs(o.executablePath) {
			return nil, invalidArgument("executable path must be absolute")
		}
		params["executablePath"] = o.executablePath
	}
	if o.runtimeDirSet || o.runtimeDir != "" {
		if !filepath.IsAbs(o.runtimeDir) {
			return nil, invalidArgument("runtime directory must be absolute")
		}
		params["runtimeDir"] = o.runtimeDir
	}
	if o.deviceScaleFactorSet {
		if err := validateScale(o.deviceScaleFactor); err != nil {
			return nil, err
		}
		params["deviceScaleFactor"] = o.deviceScaleFactor
	}
	if o.userAgent != "" {
		params["userAgent"] = o.userAgent
	}
	if o.timezone != "" {
		params["timezone"] = o.timezone
	}
	if o.userDataDir != "" {
		params["userDataDir"] = o.userDataDir
	}
	if o.viewportSet || o.viewportWidth != 0 || o.viewportHeight != 0 {
		if err := validateViewport(o.viewportWidth, o.viewportHeight); err != nil {
			return nil, err
		}
		params["viewportWidth"] = o.viewportWidth
		params["viewportHeight"] = o.viewportHeight
	}
	if o.proxy == "" {
		return params, nil
	}
	proxy, err := parseProxy(o.proxy)
	if err != nil {
		return nil, err
	}
	params["proxy"] = map[string]any{
		"server":   proxy.server,
		"username": proxy.username,
		"password": proxy.password,
	}
	return params, nil
}

const maxViewport = 10_000_000

func validateViewport(width, height int) error {
	if width <= 0 || height <= 0 || width > maxViewport || height > maxViewport {
		return invalidArgument("viewport dimensions must be positive and at most 10000000")
	}
	return nil
}

func validateScale(scale float64) error {
	if scale <= 0 || math.IsNaN(scale) || math.IsInf(scale, 0) {
		return invalidArgument("device scale factor must be finite and positive")
	}
	return nil
}

type proxyConfig struct {
	server   string
	username string
	password string
}

func parseProxy(value string) (proxyConfig, error) {
	parsed, err := url.Parse(value)
	if err != nil || (parsed.Scheme != "socks5" && parsed.Scheme != "http") {
		return proxyConfig{}, invalidArgument("proxy must use socks5:// or http://")
	}
	if parsed.Hostname() == "" || parsed.Port() == "" {
		return proxyConfig{}, invalidArgument("proxy must include host and port")
	}
	if (parsed.Path != "" && parsed.Path != "/") || parsed.RawQuery != "" || parsed.Fragment != "" {
		return proxyConfig{}, invalidArgument("proxy cannot include a path, query, or fragment")
	}
	username := ""
	password := ""
	if parsed.User != nil {
		username = parsed.User.Username()
		password, _ = parsed.User.Password()
	}
	if (username == "") != (password == "") {
		return proxyConfig{}, invalidArgument("proxy credentials require both username and password")
	}
	return proxyConfig{
		server:   parsed.Scheme + "://" + net.JoinHostPort(parsed.Hostname(), parsed.Port()),
		username: username,
		password: password,
	}, nil
}

// NewPage opens a tab and navigates it to url, verified like Page.Goto.
func (b *Browser) NewPage(ctx context.Context, url string, options ...ActionOption) (*Page, error) {
	config := configure(options)
	config.shape(Navigate{URL: url})
	if config.misuse != "" {
		return nil, invalidArgument("%s", config.misuse)
	}
	pageID, err := b.createPage(ctx)
	if err != nil {
		return nil, err
	}
	page := &Page{id: pageID, b: b}
	if url == "" {
		return page, nil
	}
	if _, err := page.Goto(ctx, url, options...); err != nil {
		if cleanupErr := b.closeCreatedTab(pageID); cleanupErr != nil && !errors.Is(cleanupErr, ErrClosed) && !errors.Is(cleanupErr, CodeBrowserLost) {
			return nil, errors.Join(err, sdkError(CodeCleanupFailed.Class(), CodeCleanupFailed, cleanupErr, "closing the new tab after its navigation failed"))
		}
		return nil, err
	}
	return page, nil
}

type createdPage struct {
	id  string
	err error
}

func (b *Browser) createPage(ctx context.Context) (string, error) {
	if ctx.Err() != nil {
		return "", &notSent{contextError(ctx)}
	}
	callCtx, cancel := context.WithCancel(context.WithoutCancel(ctx))
	created := make(chan createdPage, 1)
	go func() {
		var res struct {
			PageID string `json:"pageId"`
		}
		err := b.t.call(callCtx, "browser.new_page", map[string]any{}, &res)
		if err == nil && res.PageID == "" {
			err = sdkError(ClassProtocol, CodeDecodeFailed, nil, "browser.new_page returned no pageId")
		}
		created <- createdPage{id: res.PageID, err: err}
	}()
	select {
	case page := <-created:
		cancel()
		return page.id, page.err
	case <-ctx.Done():
		b.cleanUpAbandonedCreation(created, cancel)
		return "", contextError(ctx)
	}
}

func (b *Browser) cleanUpAbandonedCreation(created <-chan createdPage, cancel context.CancelFunc) {
	finished := make(chan struct{})
	b.cleanupMu.Lock()
	b.cleanups = append(b.cleanups, finished)
	b.cleanupMu.Unlock()
	go func() {
		defer close(finished)
		defer cancel()
		timer := time.NewTimer(closeTimeout)
		defer timer.Stop()
		select {
		case page := <-created:
			var unsent *notSent
			switch {
			case page.err == nil:
				if err := b.closeCreatedTab(page.id); err != nil {
					b.recordCleanupFailure(sdkError(CodeCleanupFailed.Class(), CodeCleanupFailed, err, "closing a tab created after its NewPage was abandoned"))
				}
			case !answeredByServer(page.err) && !errors.As(page.err, &unsent):
				b.recordCleanupFailure(sdkError(CodeCleanupUncertain.Class(), CodeCleanupUncertain, page.err, "an abandoned NewPage may have left a tab open"))
			}
		case <-timer.C:
			b.recordCleanupFailure(sdkError(CodeCleanupUncertain.Class(), CodeCleanupUncertain, nil, "an abandoned NewPage did not return its page ID within %s; a borrowed browser may retain the tab", closeTimeout))
		}
	}()
}

func (b *Browser) recordCleanupFailure(err error) {
	b.cleanupMu.Lock()
	b.cleanupErrs = append(b.cleanupErrs, err)
	b.cleanupMu.Unlock()
}

func (b *Browser) closeCreatedTab(pageID string) error {
	ctx, cancel := context.WithTimeout(context.Background(), closeTimeout)
	defer cancel()
	return b.CloseTab(ctx, pageID)
}

// Tabs lists the open tabs.
func (b *Browser) Tabs(ctx context.Context) ([]TabInfo, error) {
	var res struct {
		Tabs []TabInfo `json:"tabs"`
	}
	err := b.t.call(ctx, "browser.tabs", map[string]any{}, &res)
	return res.Tabs, err
}

// Page returns a handle for an existing tab ID, such as one from Tabs.
func (b *Browser) Page(pageID string) *Page {
	return &Page{id: pageID, b: b}
}

// CloseTab closes a tab. When the tab closed but held input could not be
// released, the error matches CodeCleanupFailed.
func (b *Browser) CloseTab(ctx context.Context, pageID string) error {
	var result struct {
		CleanupError string `json:"cleanupError"`
	}
	if err := b.t.call(ctx, "browser.close_tab", map[string]any{"pageId": pageID}, &result); err != nil {
		return err
	}
	if result.CleanupError != "" {
		return codedError(CodeCleanupFailed, "the tab closed but input cleanup failed: "+result.CleanupError)
	}
	return nil
}

// Close ends the session and stops eoka-server, and Chrome too when eoka
// launched it. Shutdown runs in the background with its own 45s grace period,
// after which the process is stopped; ctx only bounds how long Close waits for
// it. If ctx ends first, Close returns a CodeCancelled or CodeDeadlineExceeded
// *Error that matches ctx.Err() with errors.Is while shutdown continues, and a
// later Close (for example with context.Background()) waits for it to finish
// and returns its result. It is safe to call more than once.
func (b *Browser) Close(ctx context.Context) error {
	b.closeOnce.Do(func() {
		go b.close(closeTimeout)
	})
	select {
	case <-b.closeDone:
		return b.closeErr
	case <-ctx.Done():
		return contextError(ctx)
	}
}

func (b *Browser) close(grace time.Duration) {
	defer close(b.closeDone)
	ctx, cancel := context.WithTimeout(context.Background(), grace)
	defer cancel()
	b.awaitCreationCleanups(ctx)
	b.closeErr = b.t.call(ctx, "server.shutdown", map[string]any{}, nil)
	b.t.shutdown()
	defer b.joinCleanupFailures()
	if b.processDone == nil {
		return
	}
	go func() {
		b.processErr = b.cmd.Wait()
		close(b.processDone)
	}()
	select {
	case <-b.processDone:
		if b.closeErr == nil && b.processErr != nil {
			b.closeErr = sdkError(CodeCleanupFailed.Class(), CodeCleanupFailed, b.processErr, "eoka-server exited with an error")
		}
	case <-ctx.Done():
		killProcessTree(b.cmd)
		<-b.processDone
		if b.closeErr == nil {
			b.closeErr = sdkError(CodeCleanupUncertain.Class(), CodeCleanupUncertain, contextError(ctx), "graceful shutdown exceeded %s, so eoka-server was killed", grace)
		}
	}
}

func (b *Browser) awaitCreationCleanups(ctx context.Context) {
	b.cleanupMu.Lock()
	pending := append([]chan struct{}(nil), b.cleanups...)
	b.cleanupMu.Unlock()
	for _, finished := range pending {
		select {
		case <-finished:
		case <-ctx.Done():
			return
		}
	}
}

func (b *Browser) joinCleanupFailures() {
	b.cleanupMu.Lock()
	failures := append([]error(nil), b.cleanupErrs...)
	b.cleanupMu.Unlock()
	if len(failures) != 0 {
		b.closeErr = errors.Join(append([]error{b.closeErr}, failures...)...)
	}
}
