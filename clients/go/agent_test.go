package eoka

import (
	"context"
	"encoding/json"
	"errors"
	"strings"
	"testing"
)

func TestAgentStepRetainsGeneratedIdentityOnRPCFailure(t *testing.T) {
	var admitted string
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		if method != "agent.step" {
			t.Fatalf("unexpected method %s", method)
		}
		var request struct {
			OperationID string `json:"operation_id"`
		}
		if err := json.Unmarshal(params, &request); err != nil {
			t.Fatal(err)
		}
		admitted = request.OperationID
		return nil, &rpcError{Code: ClassUnknownMethod, Message: "unavailable"}
	})
	result, err := page.AgentStep(context.Background(), AgentStepRequest{Action: PressKey{Key: "Tab"}})
	if len(admitted) != 36 || result.OperationID != admitted || err == nil || !strings.Contains(err.Error(), admitted) {
		t.Fatalf("missing recovery identity: %q %#v %v", admitted, result, err)
	}
}

func TestAgentStepEncodesTheAgentActionShape(t *testing.T) {
	cases := map[string]AgentAction{
		`{"kind":"click","target":"role:button:Save"}`:                           Click{Target: Role("button").Named("Save")},
		`{"input_mode":"bulk","kind":"fill","target":"label:Email","value":"a"}`: Fill{Target: Label("Email"), Value: "a", Mode: InputBulk},
		`{"kind":"select","target":"css:#plan","value":"pro"}`:                   Select{Target: CSS("#plan"), Values: []string{"pro"}},
		`{"kind":"select","target":"id:plan","value":"pro"}`:                     SelectOption{Target: ID("plan"), Value: "pro"},
		`{"kind":"back"}`: History{Delta: -1},
		`{"kind":"navigate","url":"https://a.test/"}`: Navigate{URL: "https://a.test/"},
	}
	for want, action := range cases {
		data, err := json.Marshal(AgentStepRequest{Action: action})
		if err != nil {
			t.Fatalf("%T: %v", action, err)
		}
		var got struct {
			Action json.RawMessage `json:"action"`
		}
		_ = json.Unmarshal(data, &got)
		if string(got.Action) != want {
			t.Errorf("%T encodes %s, want %s", action, got.Action, want)
		}
	}
	for _, action := range []AgentAction{
		Click{Target: CSS("a"), Double: true}, Click{Target: Text("Go").Exact()}, Click{Target: CSS("li").Nth(1)},
		Select{Target: CSS("s"), Values: []string{"a", "b"}}, History{Delta: 0}, Drag{Target: CSS("a")}, Type{Text: "x"}, nil,
	} {
		if _, err := json.Marshal(AgentStepRequest{Action: action}); !errors.Is(err, CodeInvalidParams) {
			t.Errorf("%#v: got %v, want invalid_params", action, err)
		}
	}
}
