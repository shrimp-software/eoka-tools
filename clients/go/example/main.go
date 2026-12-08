package main

import (
	"context"
	"errors"
	"fmt"
	"log"
	"net/url"
	"os"
	"time"

	eoka "github.com/shrimp-software/eoka-tools/clients/go"
)

func main() {
	if err := run(); err != nil {
		log.Fatalf("example: %v", err)
	}
}

func run() error {
	ctx, cancel := context.WithTimeout(context.Background(), 60*time.Second)
	defer cancel()

	b, err := eoka.Launch(ctx, eoka.WithHeadless(true), eoka.WithStderr(os.Stderr))
	if err != nil {
		return fmt.Errorf("launch: %w", err)
	}
	defer func() {
		closeCtx, closeCancel := context.WithTimeout(context.Background(), 10*time.Second)
		defer closeCancel()
		if err := b.Close(closeCtx); err != nil {
			log.Printf("close: %v", err)
		}
	}()

	fixture := `<title>Durable action example</title><input id="user"><button id="submit" onclick="document.getElementById('status').textContent='Saved'">Save</button><p id="status"></p>`
	page, err := b.NewPage(ctx, "data:text/html,"+url.PathEscape(fixture))
	if err != nil {
		return fmt.Errorf("new page: %w", err)
	}

	title, err := page.Title(ctx)
	if err != nil {
		return fmt.Errorf("title: %w", err)
	}
	fmt.Printf("page title: %s\n", title)

	if _, err := page.Fill(ctx, eoka.CSS("input#user"), "bob"); err != nil {
		return fmt.Errorf("fill: %w", err)
	}
	operationID := eoka.NewOperationID()
	receipt, err := page.Click(ctx, eoka.Role("button").Named("Save"), eoka.ExpectText(eoka.CSS("#status"), "Saved"), eoka.WithOperationID(operationID))
	if err != nil {
		var operationErr *eoka.OperationError
		if !errors.As(err, &operationErr) || !operationErr.Uncertain {
			return fmt.Errorf("click: %w", err)
		}
		record, waitErr := b.WaitOperation(ctx, operationID)
		if waitErr != nil || record.Outcome != eoka.OutcomeVerifiedComplete || record.Receipt == nil {
			return fmt.Errorf("click outcome unknown (%w); recovery: %v", err, waitErr)
		}
		receipt = *record.Receipt
	}
	fmt.Printf("click %s in %s, effect %q\n", receipt.Outcome, receipt.Elapsed(), receipt.Effect)

	text, err := page.Text(ctx)
	if err != nil {
		return fmt.Errorf("text: %w", err)
	}
	fmt.Printf("page text (first 200 chars): %.200s\n", text)

	png, err := page.Screenshot(ctx)
	if err != nil {
		return fmt.Errorf("screenshot: %w", err)
	}

	f, err := os.CreateTemp("", "eoka-example-*.png")
	if err != nil {
		return fmt.Errorf("create temp file: %w", err)
	}
	defer f.Close()

	if _, err := f.Write(png); err != nil {
		return fmt.Errorf("write screenshot: %w", err)
	}
	fmt.Printf("screenshot written to %s\n", f.Name())

	return nil
}
