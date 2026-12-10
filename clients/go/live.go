package eoka

import (
	"cmp"
	"context"
	"time"
)

const (
	defaultHandoffWait = 30 * time.Second
	maxHandoffWait     = 10 * time.Minute
)

// HandoffState says who has the browser during a handoff.
type HandoffState string

const (
	// HandoffWithHuman means the person has control and has not handed back yet.
	HandoffWithHuman HandoffState = "with_human"
	// HandoffReturned means the person pressed Hand back.
	HandoffReturned HandoffState = "returned"
	// HandoffCancelled means the live view stopped before the person handed back.
	HandoffCancelled HandoffState = "cancelled"
)

// Handoff is a request for a person to take over the browser.
type Handoff struct {
	// Reason is what the person was asked to do.
	Reason string `json:"reason"`
	// State says who has the browser.
	State HandoffState `json:"state"`
	// Note is what the person typed when handing back. It is untrusted text.
	Note string `json:"note,omitempty"`
	// RequestedAtMs is when the handoff started, in Unix milliseconds.
	RequestedAtMs int64 `json:"requested_at_ms"`
	// EndedAtMs is when the handoff ended, in Unix milliseconds, or 0 while it is open.
	EndedAtMs int64 `json:"ended_at_ms,omitempty"`
}

// LiveView is a local page that streams the browser to a person.
type LiveView struct {
	// URL opens the live view. It carries a secret token after #: share it
	// only with the person who should see and control this browser.
	URL string `json:"url"`
	// Control reports whether viewers can use the mouse and keyboard now.
	Control bool `json:"control"`
	// Viewers counts the open live views.
	Viewers int `json:"viewers"`
	// TabID is the tab being shown.
	TabID string `json:"tab_id,omitempty"`
	// Handoff is the latest handoff, if one was requested.
	Handoff *Handoff `json:"handoff,omitempty"`
}

// LiveViewOptions configures StartLiveView.
type LiveViewOptions struct {
	// Control lets viewers use the mouse and keyboard, not only watch.
	Control bool `json:"control"`
}

// StartLiveView starts a live view of this page on 127.0.0.1 and returns its
// URL. Calling it again returns the running view with options.Control applied.
// Input from the view reaches the page as trusted native events.
func (p *Page) StartLiveView(ctx context.Context, options LiveViewOptions) (LiveView, error) {
	var result LiveView
	err := p.call(ctx, opLiveStart, map[string]any{"control": options.Control}, &result)
	return result, err
}

// Handoff asks a person to take over this page, for an MFA code, a login or a
// captcha. It returns the live view whose URL to give them; they get control
// until they press Hand back. Wait for that with WaitForHandback before acting
// on the page again.
func (p *Page) Handoff(ctx context.Context, reason string) (LiveView, error) {
	var result LiveView
	err := p.call(ctx, opLiveHandoff, map[string]any{"reason": reason}, &result)
	return result, err
}

// WaitForHandback waits up to timeout (default 30s, at most 10m; a sooner ctx
// deadline shortens it) for the person to hand back. Running out of time is
// not an error: the result's Handoff.State is still HandoffWithHuman.
func (p *Page) WaitForHandback(ctx context.Context, timeout time.Duration) (LiveView, error) {
	var result LiveView
	if timeout < 0 {
		return result, invalidArgument("WaitForHandback timeout must not be negative, got %s", timeout)
	}
	budget := cmp.Or(timeout, defaultHandoffWait)
	if budget > maxHandoffWait {
		return result, invalidArgument("WaitForHandback timeout must be at most %s, got %s", maxHandoffWait, budget)
	}
	wait := max(time.Millisecond, serverWait(ctx, budget))
	err := p.call(ctx, opLiveWait, map[string]any{"timeout_ms": wait.Milliseconds()}, &result)
	return result, err
}

// StopLiveView stops the live view, disconnects its viewers and cancels an
// open handoff. It returns the handoff as it ended, if there was one.
func (p *Page) StopLiveView(ctx context.Context) (*Handoff, error) {
	var result struct {
		Handoff *Handoff `json:"handoff"`
	}
	err := p.call(ctx, opLiveStop, nil, &result)
	return result.Handoff, err
}
