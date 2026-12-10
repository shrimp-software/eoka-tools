package eoka

import (
	"encoding/json"
	"testing"
)

func FakePage(t *testing.T, handle func(method string, params json.RawMessage) any) *Page {
	return newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		return handle(method, params), nil
	})
}

func Advertise(page *Page, methods ...string) {
	page.b.t.mu.Lock()
	defer page.b.t.mu.Unlock()
	for _, method := range methods {
		page.b.t.methods[method] = true
	}
}
