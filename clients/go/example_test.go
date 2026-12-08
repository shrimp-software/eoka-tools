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

	if _, err := page.Fill(ctx, eoka.Label("Email"), "ada@example.com"); err != nil {
		log.Fatal(err)
	}
	receipt, err := page.Click(ctx, eoka.Role("button", "Sign in"),
		eoka.Expect(eoka.ExpectURLContains("/home")),
		eoka.Timeout(10*time.Second),
	)
	if err != nil {
		log.Fatal(err)
	}
	fmt.Println(receipt.Outcome, receipt.Elapsed())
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

	_, err = page.Click(ctx, "#save", eoka.Expect(eoka.ExpectText("#status", "Saved")))
	var opErr *eoka.OperationError
	switch {
	case err == nil:
		fmt.Println("saved")
	case errors.As(err, &opErr) && opErr.Uncertain:
		record, recoverErr := browser.WaitOperation(ctx, opErr.OperationID, 0)
		fmt.Println("the click may have landed:", record.Outcome, recoverErr)
	case errors.Is(err, eoka.ErrCodeDialogOpen), errors.Is(err, eoka.CodeDialogOpen):
		fmt.Println("a dialog is open; accept or dismiss it first")
	default:
		log.Fatal(err)
	}
}

func ExamplePage_Do() {
	ctx := context.Background()
	browser, err := eoka.Launch(ctx)
	if err != nil {
		log.Fatal(err)
	}
	defer browser.Close(ctx)
	page, err := browser.NewPage(ctx, "https://your-app.example/settings")
	if err != nil {
		log.Fatal(err)
	}

	steps := []eoka.Action{
		eoka.Fill{Target: eoka.Label("Display name"), Value: "Ada"},
		eoka.Select{Target: eoka.Label("Theme"), Values: []string{"dark"}},
	}
	for _, step := range steps {
		if _, err := page.Do(ctx, step); err != nil {
			log.Fatal(err)
		}
	}
	if _, err := page.Do(ctx, eoka.Click{Target: eoka.Text("Save"), Human: true}, eoka.Expect(eoka.ExpectVisible(eoka.Text("Saved")))); err != nil {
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
