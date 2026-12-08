package eoka

import (
	"encoding/json"
	"testing"
)

func TestExpectationsMarshalToTheServerShape(t *testing.T) {
	cases := map[string]struct {
		got  *Expectation
		want string
	}{
		"text":             {ExpectText("css:#status", "Saved"), `{"kind":"text","target":"css:#status","value":"Saved"}`},
		"text contains":    {ExpectTextContains("text:Order", "#"), `{"contains":true,"kind":"text","target":"text:Order","value":"#"}`},
		"url":              {ExpectURL("https://a.test/done"), `{"kind":"url","value":"https://a.test/done"}`},
		"url contains":     {ExpectURLContains("/done"), `{"contains":true,"kind":"url","value":"/done"}`},
		"empty value":      {ExpectValue("label:Email", ""), `{"kind":"value","target":"label:Email","value":""}`},
		"visible":          {ExpectVisible("role:dialog"), `{"kind":"visible","target":"role:dialog"}`},
		"hidden":           {ExpectHidden("css:.spinner"), `{"kind":"hidden","target":"css:.spinner"}`},
		"focused":          {ExpectFocused("id:q"), `{"kind":"focused","target":"id:q"}`},
		"disabled":         {ExpectEnabled("role:button:Pay", false), `{"enabled":false,"kind":"enabled","target":"role:button:Pay"}`},
		"checked":          {ExpectChecked("label:Agree", true), `{"checked":true,"kind":"checked","target":"label:Agree"}`},
		"no options":       {ExpectSelected("css:select"), `{"kind":"selected","target":"css:select","values":[]}`},
		"selected":         {ExpectSelected("css:select", "a", "b"), `{"kind":"selected","target":"css:select","values":["a","b"]}`},
		"document ready":   {ExpectDocumentReady(), `{"kind":"document_ready"}`},
		"download started": {ExpectDownloadStarted(), `{"kind":"download_started"}`},
		"network idle":     {ExpectNetworkIdle(500), `{"idle_ms":500,"kind":"network_idle"}`},
		"all":              {ExpectAll(ExpectURLContains("/done"), ExpectVisible("css:h1")), `{"conditions":[{"contains":true,"kind":"url","value":"/done"},{"kind":"visible","target":"css:h1"}],"kind":"all"}`},
	}
	for name, c := range cases {
		got, err := json.Marshal(c.got)
		if err != nil || string(got) != c.want {
			t.Errorf("%s: got %s (%v), want %s", name, got, err, c.want)
		}
	}
	options, err := json.Marshal(ActionOptions{Expect: ExpectURL("https://a.test")})
	if err != nil || string(options) != `{"expect":{"kind":"url","value":"https://a.test"}}` {
		t.Fatalf("ActionOptions lost its expectation: %s (%v)", options, err)
	}
	empty, _ := json.Marshal(ActionOptions{})
	if string(empty) != `{}` {
		t.Fatalf("an absent expectation must be omitted: %s", empty)
	}
	var decoded Expectation
	if err := json.Unmarshal([]byte(`{"kind":"visible","target":"css:h1"}`), &decoded); err != nil || decoded.Kind() != "visible" {
		t.Fatalf("decoded expectation lost its kind: %q (%v)", decoded.Kind(), err)
	}
}
