package eoka_test

import (
	"context"
	"errors"
	"fmt"
	"log"
	"time"

	eoka "github.com/shrimp-software/eoka-tools/clients/go"
)

func ExampleLaunch() {
	ctx := context.Background()
	browser, err := eoka.Launch(ctx)
	if err != nil {
		log.Fatal(err)
	}
	defer browser.Close(ctx)

	page, err := browser.NewPage(ctx, "https://example.com")
	if err != nil {
		log.Fatal(err)
	}
	title, err := page.Title(ctx)
	if err != nil {
		log.Fatal(err)
	}
	fmt.Println(title)
}

func ExamplePage_Click() {
	ctx, cancel := context.WithTimeout(context.Background(), 30*time.Second)
	defer cancel()
	browser, err := eoka.Launch(ctx)
	if err != nil {
		log.Fatal(err)
	}
	defer browser.Close(context.Background())
	page, err := browser.NewPage(ctx, "https://your-app.example/login")
	if err != nil {
		log.Fatal(err)
	}

	if err := page.Fill(ctx, "#email", "ada@example.com"); err != nil {
		log.Fatal(err)
	}
	err = page.Click(ctx, "button[type=submit]", eoka.ActionOptions{
		Expect: eoka.ExpectURLContains("/home"),
	})
	if err != nil {
		log.Fatal(err)
	}
}

func ExampleOperationError() {
	ctx := context.Background()
	browser, err := eoka.Launch(ctx)
	if err != nil {
		log.Fatal(err)
	}
	defer browser.Close(ctx)
	page, err := browser.NewPage(ctx, "https://your-app.example/form")
	if err != nil {
		log.Fatal(err)
	}

	err = page.Click(ctx, "#save", eoka.ActionOptions{Expect: eoka.ExpectText("css:#status", "Saved")})
	var opErr *eoka.OperationError
	switch {
	case err == nil:
		fmt.Println("saved")
	case errors.As(err, &opErr) && opErr.Uncertain:
		record, recoverErr := browser.WaitOperation(ctx, opErr.OperationID, 0)
		fmt.Println("the click may have landed:", record.Outcome, recoverErr)
	case eoka.HasCode(err, eoka.ErrCodeDialogOpen):
		fmt.Println("a dialog is open; accept or dismiss it first")
	default:
		log.Fatal(err)
	}
}

func ExampleEvaluateAs() {
	ctx := context.Background()
	browser, err := eoka.Launch(ctx)
	if err != nil {
		log.Fatal(err)
	}
	defer browser.Close(ctx)
	page, err := browser.NewPage(ctx, "https://example.com")
	if err != nil {
		log.Fatal(err)
	}

	links, err := eoka.EvaluateAs[int](ctx, page, "() => document.links.length")
	if err != nil {
		log.Fatal(err)
	}
	fmt.Println(links)
}
