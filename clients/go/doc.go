// Package eoka drives a real Chrome through eoka-server, the eoka sidecar.
//
// Launch starts the server and Chrome; Connect attaches to a Chrome that is
// already running. Pages run verified actions: each one returns a Receipt only
// once its result is proven, either by the action's own check (Fill, Goto,
// Focus) or by an Expectation passed with Expect (Click, Type, PressKey,
// Submit, Drag).
//
//	browser, err := eoka.Launch(ctx)
//	if err != nil {
//		return err
//	}
//	defer browser.Close(ctx)
//	page, err := browser.NewPage(ctx, "https://example.com/login")
//	if err != nil {
//		return err
//	}
//	if _, err := page.Fill(ctx, eoka.Label("Email"), "ada@example.com"); err != nil {
//		return err
//	}
//	_, err = page.Click(ctx, eoka.Role("button").Named("Sign in"),
//		eoka.Expect(eoka.ExpectURLContains("/dashboard")))
//
// A plain string Locator is a CSS selector; Text, Role, Label, Placeholder and
// ID build the other kinds.
//
// Failures are *Error or *OperationError values that match Code constants with
// errors.Is. When OperationError.Uncertain is true the input may have reached
// the page, so recover the record with Browser.WaitOperation before retrying.
// Every call takes a context.Context and stops waiting when it is done; an
// action already sent keeps running in Chrome until its own deadline, so cancel
// it with Browser.CancelOperation if it must stop. After Close, or if
// eoka-server exits, calls fail with errors matching ErrClosed.
package eoka
