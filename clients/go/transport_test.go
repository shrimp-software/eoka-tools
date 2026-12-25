package eoka

import (
	"context"
	"encoding/json"
	"errors"
	"strings"
	"testing"
	"time"
)

func TestTransportContextTimeout(t *testing.T) {
	block := make(chan struct{})
	t.Cleanup(func() { close(block) })

	tr := newFakeTransport(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		<-block
		return map[string]any{}, nil
	})

	ctx, cancel := context.WithTimeout(context.Background(), 50*time.Millisecond)
	defer cancel()

	err := tr.call(ctx, "wait", map[string]any{"pageId": "p1", "selector": "#x", "timeout": int64(1000)}, nil)
	if !errors.Is(err, context.DeadlineExceeded) {
		t.Fatalf("expected context.DeadlineExceeded, got %v", err)
	}

	tr.mu.Lock()
	n := len(tr.pending)
	tr.mu.Unlock()
	if n != 0 {
		t.Fatalf("pending map leaked %d entries after context timeout", n)
	}
}

func TestTransportCancelsAnAbandonedRequestOnTheServer(t *testing.T) {
	block := make(chan struct{})
	t.Cleanup(func() { close(block) })
	cancelled := make(chan json.RawMessage, 1)
	tr := newFakeTransport(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		if method == "requests.cancel" {
			cancelled <- params
			return map[string]any{}, nil
		}
		<-block
		return map[string]any{}, nil
	})
	tr.capabilities = map[string]bool{"requestCancellation": true}
	ctx, cancel := context.WithCancel(context.Background())
	time.AfterFunc(50*time.Millisecond, cancel)
	if err := tr.call(ctx, "wait", map[string]any{"pageId": "p1"}, nil); !errors.Is(err, context.Canceled) {
		t.Fatalf("expected context.Canceled, got %v", err)
	}
	select {
	case params := <-cancelled:
		if string(params) != `{"requestId":1}` {
			t.Fatalf("requests.cancel params: %s", params)
		}
	case <-time.After(2 * time.Second):
		t.Fatal("an abandoned request must be cancelled on the server")
	}
}

func TestTransportLargePayload(t *testing.T) {
	const size = 200 * 1024
	want := strings.Repeat("eoka-html-payload-", size/18+1)[:size]

	tr := newFakeTransport(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		return map[string]any{"html": want}, nil
	})

	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()

	var res struct {
		HTML string `json:"html"`
	}
	if err := tr.call(ctx, "content", map[string]any{"pageId": "p1"}, &res); err != nil {
		t.Fatalf("call: %v", err)
	}
	if len(res.HTML) != size {
		t.Fatalf("payload truncated: got %d bytes, want %d", len(res.HTML), size)
	}
	if res.HTML != want {
		t.Fatal("payload content does not round-trip exactly")
	}
}
