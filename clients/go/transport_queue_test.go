package eoka

import (
	"context"
	"encoding/json"
	"errors"
	"math/rand"
	"sync"
	"sync/atomic"
	"testing"
	"time"
)

type countedContext struct {
	context.Context
	waits *atomic.Int64
}

func (c countedContext) Done() <-chan struct{} {
	c.waits.Add(1)
	return c.Context.Done()
}

func gatedTransport(t *testing.T, limit int) (*transport, chan struct{}) {
	t.Helper()
	gate := make(chan struct{})
	tr := newFakeTransport(t, func(int64, string, json.RawMessage) (any, *rpcError) {
		<-gate
		return map[string]any{}, nil
	})
	tr.inFlightLimit = limit
	return tr, gate
}

func waitForFullTransport(t *testing.T, tr *transport) {
	t.Helper()
	deadline := time.Now().Add(5 * time.Second)
	for {
		tr.mu.Lock()
		full := len(tr.pending) >= tr.inFlightLimit
		tr.mu.Unlock()
		if full {
			return
		}
		if time.Now().After(deadline) {
			t.Fatal("the transport never filled")
		}
		time.Sleep(time.Millisecond)
	}
}

func TestQueuedCallsWakeAFewTimesEach(t *testing.T) {
	const calls = 2000
	tr, gate := gatedTransport(t, 8)
	base, cancel := context.WithTimeout(context.Background(), 30*time.Second)
	defer cancel()
	var waits atomic.Int64
	var group sync.WaitGroup
	for range calls {
		group.Add(1)
		go func() {
			defer group.Done()
			if err := tr.dispatch(countedContext{base, &waits}, "info", nil, nil); err != nil {
				t.Errorf("queued call: %v", err)
			}
		}()
	}
	waitForFullTransport(t, tr)
	time.Sleep(50 * time.Millisecond)
	close(gate)
	group.Wait()
	if total := waits.Load(); total > calls*10 {
		t.Fatalf("%d queued calls waited %d times", calls, total)
	}
}

func TestQueuedCallsSurviveCancelledNeighbours(t *testing.T) {
	for seed := range int64(20) {
		chance := rand.New(rand.NewSource(seed))
		tr, gate := gatedTransport(t, 1+chance.Intn(4))
		base, cancel := context.WithTimeout(context.Background(), 20*time.Second)
		var group sync.WaitGroup
		for range 300 {
			ctx, stop := base, context.CancelFunc(func() {})
			dropped := chance.Intn(2) == 0
			if dropped {
				ctx, stop = context.WithTimeout(base, time.Duration(chance.Intn(4000))*time.Microsecond)
			}
			group.Add(1)
			go func() {
				defer group.Done()
				defer stop()
				err := tr.call(ctx, "info", nil, nil)
				if err != nil && (!dropped || !errors.Is(err, context.DeadlineExceeded)) {
					t.Errorf("queued call: %v", err)
				}
			}()
		}
		time.Sleep(time.Millisecond)
		close(gate)
		group.Wait()
		cancel()
	}
}

func TestClosingEndsEveryQueuedCall(t *testing.T) {
	const calls = 200
	tr, gate := gatedTransport(t, 2)
	defer close(gate)
	results := make(chan error, calls)
	for range calls {
		go func() { results <- tr.call(context.Background(), "info", nil, nil) }()
	}
	waitForFullTransport(t, tr)
	tr.shutdown()
	for range calls {
		select {
		case err := <-results:
			if !errors.Is(err, ErrClosed) {
				t.Fatalf("expected ErrClosed, got %v", err)
			}
		case <-time.After(5 * time.Second):
			t.Fatal("a queued call outlived its session")
		}
	}
}
