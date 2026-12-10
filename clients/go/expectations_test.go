package eoka

import (
	"encoding/json"
	"errors"
	"testing"
)

func mustParse(line string) Locator {
	locator, err := ParseLocator(line)
	if err != nil {
		panic(err)
	}
	return locator
}

func TestExpectationsMarshalToTheServerShape(t *testing.T) {
	cases := map[string]struct {
		got  *Expectation
		want string
	}{
		"text":             {ExpectText(mustParse("css:#status"), "Saved"), `{"kind":"text","target":{"query":{"kind":"css","selector":"#status"}},"value":"Saved"}`},
		"text contains":    {ExpectTextContains(mustParse("text:Order"), "#"), `{"contains":true,"kind":"text","target":{"query":{"kind":"text","text":"Order"}},"value":"#"}`},
		"url":              {ExpectURL("https://a.test/done"), `{"kind":"url","value":"https://a.test/done"}`},
		"url contains":     {ExpectURLContains("/done"), `{"contains":true,"kind":"url","value":"/done"}`},
		"empty value":      {ExpectValue(mustParse("label:Email"), ""), `{"kind":"value","target":{"query":{"kind":"label","text":"Email"}},"value":""}`},
		"visible":          {ExpectVisible(mustParse("role:dialog")), `{"kind":"visible","target":{"query":{"kind":"role","role":"dialog"}}}`},
		"hidden":           {ExpectHidden(mustParse("css:.spinner")), `{"kind":"hidden","target":{"query":{"kind":"css","selector":".spinner"}}}`},
		"focused":          {ExpectFocused(mustParse("id:q")), `{"kind":"focused","target":"id:q"}`},
		"disabled":         {ExpectEnabled(mustParse("role:button:Pay"), false), `{"enabled":false,"kind":"enabled","target":{"query":{"kind":"role","role":"button","name":"Pay"}}}`},
		"checked":          {ExpectChecked(mustParse("label:Agree"), true), `{"checked":true,"kind":"checked","target":{"query":{"kind":"label","text":"Agree"}}}`},
		"no options":       {ExpectSelected(mustParse("css:select")), `{"kind":"selected","target":{"query":{"kind":"css","selector":"select"}},"values":[]}`},
		"selected":         {ExpectSelected(mustParse("css:select"), "a", "b"), `{"kind":"selected","target":{"query":{"kind":"css","selector":"select"}},"values":["a","b"]}`},
		"document ready":   {ExpectDocumentReady(), `{"kind":"document_ready"}`},
		"download started": {ExpectDownloadStarted(), `{"kind":"download_started"}`},
		"network idle":     {ExpectNetworkIdle(500), `{"idle_ms":500,"kind":"network_idle"}`},
		"all":              {ExpectAll(ExpectURLContains("/done"), ExpectVisible(mustParse("css:h1"))), `{"conditions":[{"contains":true,"kind":"url","value":"/done"},{"kind":"visible","target":{"query":{"kind":"css","selector":"h1"}}}],"kind":"all"}`},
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

func TestLocatorNthAndInFrameEncodeIndexAndFrame(t *testing.T) {
	cases := map[string]Locator{
		`{"query":{"kind":"css","selector":"li"},"index":2}`:                          CSS("li").Nth(2),
		`{"query":{"kind":"role","role":"button","name":"Save"},"frame_id":"F1"}`:     Role("button").Named("Save").InFrame("F1"),
		`{"query":{"kind":"css","selector":"[id=\"a\\\"b\"]"},"index":0}`:             ID(`a"b`).Nth(0),
		`{"query":{"kind":"text","text":"Go","exact":true},"index":1,"frame_id":"F"}`: Text("Go").Exact().Nth(1).InFrame("F"),
		`"id:save"`: ID("save"),
	}
	for want, locator := range cases {
		got, err := json.Marshal(locator)
		if err != nil || string(got) != want {
			t.Errorf("Marshal(%s) = %s, %v; want %s", locator, got, err, want)
		}
	}
}

func TestNavigateRefusesHeadersWithReferrer(t *testing.T) {
	_, err := json.Marshal(Navigate{URL: "https://a.test/", Referrer: "https://r.test/", Headers: map[string]string{"X": "1"}})
	if !errors.Is(err, CodeInvalidParams) {
		t.Fatalf("Navigate with both = %v", err)
	}
}
