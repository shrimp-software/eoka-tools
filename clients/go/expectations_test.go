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
		"text":             {ExpectText(ParseLocator("css:#status"), "Saved"), `{"kind":"text","target":{"query":{"kind":"css","selector":"#status"}},"value":"Saved"}`},
		"text contains":    {ExpectTextContains(ParseLocator("text:Order"), "#"), `{"contains":true,"kind":"text","target":{"query":{"kind":"text","text":"Order"}},"value":"#"}`},
		"url":              {ExpectURL("https://a.test/done"), `{"kind":"url","value":"https://a.test/done"}`},
		"url contains":     {ExpectURLContains("/done"), `{"contains":true,"kind":"url","value":"/done"}`},
		"empty value":      {ExpectValue(ParseLocator("label:Email"), ""), `{"kind":"value","target":{"query":{"kind":"label","text":"Email"}},"value":""}`},
		"visible":          {ExpectVisible(ParseLocator("role:dialog")), `{"kind":"visible","target":{"query":{"kind":"role","role":"dialog"}}}`},
		"hidden":           {ExpectHidden(ParseLocator("css:.spinner")), `{"kind":"hidden","target":{"query":{"kind":"css","selector":".spinner"}}}`},
		"focused":          {ExpectFocused(ParseLocator("id:q")), `{"kind":"focused","target":"id:q"}`},
		"disabled":         {ExpectEnabled(ParseLocator("role:button:Pay"), false), `{"enabled":false,"kind":"enabled","target":{"query":{"kind":"role","role":"button","name":"Pay"}}}`},
		"checked":          {ExpectChecked(ParseLocator("label:Agree"), true), `{"checked":true,"kind":"checked","target":{"query":{"kind":"label","text":"Agree"}}}`},
		"no options":       {ExpectSelected(ParseLocator("css:select")), `{"kind":"selected","target":{"query":{"kind":"css","selector":"select"}},"values":[]}`},
		"selected":         {ExpectSelected(ParseLocator("css:select"), "a", "b"), `{"kind":"selected","target":{"query":{"kind":"css","selector":"select"}},"values":["a","b"]}`},
		"document ready":   {ExpectDocumentReady(), `{"kind":"document_ready"}`},
		"download started": {ExpectDownloadStarted(), `{"kind":"download_started"}`},
		"all":              {ExpectAll(ExpectURLContains("/done"), ExpectVisible(ParseLocator("css:h1"))), `{"conditions":[{"contains":true,"kind":"url","value":"/done"},{"kind":"visible","target":{"query":{"kind":"css","selector":"h1"}}}],"kind":"all"}`},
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
	if err := json.Unmarshal([]byte(`{"kind":"visible","target":{"query":{"kind":"css","selector":"h1"}}}`), &decoded); err != nil || decoded.Kind() != "visible" {
		t.Fatalf("decoded expectation lost its kind: %q (%v)", decoded.Kind(), err)
	}
}
