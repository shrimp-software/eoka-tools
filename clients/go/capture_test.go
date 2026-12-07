package eoka

import (
	"context"
	"encoding/base64"
	"encoding/json"
	"errors"
	"path/filepath"
	"testing"
)

func TestScreenshotWithSendsOptionsAndDecodes(t *testing.T) {
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		want := `{"clip":{"x":1,"y":2,"width":30,"height":40},"format":"jpeg","inline":true,"pageId":"P1","quality":80}`
		if method != OpScreenshot || string(params) != want {
			return nil, &rpcError{Code: ErrCodeInvalidParams, Message: string(params)}
		}
		return map[string]any{"dataBase64": base64.StdEncoding.EncodeToString([]byte("jpeg"))}, nil
	})
	data, err := page.ScreenshotWith(context.Background(), ScreenshotOptions{Format: ScreenshotJPEG, Quality: 80, Clip: &ScreenshotClip{X: 1, Y: 2, Width: 30, Height: 40}})
	if err != nil || string(data) != "jpeg" {
		t.Fatalf("ScreenshotWith = %q, %v", data, err)
	}
	_, err = page.ScreenshotWith(context.Background(), ScreenshotOptions{FullPage: true, Clip: &ScreenshotClip{Width: 1, Height: 1}})
	if !errors.Is(err, ErrCodeInvalidParams) {
		t.Fatalf("clip with FullPage = %v, want InvalidParams", err)
	}
}

func TestScreenshotToFileSendsAnAbsolutePath(t *testing.T) {
	dir := t.TempDir()
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		var request map[string]any
		_ = json.Unmarshal(params, &request)
		if request["output"] != filepath.Join(dir, "shot.png") || request["full_page"] != true {
			return nil, &rpcError{Code: ErrCodeInvalidParams, Message: string(params)}
		}
		return map[string]any{"path": request["output"], "bytes": 42, "mimeType": "image/png"}, nil
	})
	artifact, err := page.ScreenshotToFile(context.Background(), filepath.Join(dir, "shot.png"), ScreenshotOptions{FullPage: true})
	if err != nil || artifact.Bytes != 42 || artifact.MimeType != "image/png" {
		t.Fatalf("ScreenshotToFile = %+v, %v", artifact, err)
	}
}

func TestRecordingStartsStopsAndReportsFailures(t *testing.T) {
	var recordingID string
	b := newFakeBrowser(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		var request map[string]any
		_ = json.Unmarshal(params, &request)
		switch method {
		case "recording.start":
			recordingID, _ = request["recordingId"].(string)
			if request["fps"] != float64(15) || request["pageId"] != "P1" {
				return nil, &rpcError{Code: ErrCodeInvalidParams, Message: string(params)}
			}
			return map[string]any{"recordingId": recordingID, "pageId": "P1", "path": request["path"], "state": "running"}, nil
		case "recording.stop":
			if request["recordingId"] != recordingID {
				return nil, &rpcError{Code: ErrCodeRecordingNotFound, Message: "unknown"}
			}
			return map[string]any{"recordingId": recordingID, "pageId": "P1", "path": "/tmp/a.mp4", "state": "completed", "artifact": map[string]any{"path": "/tmp/a.mp4", "bytes": 9, "mimeType": "video/mp4", "container": "mp4"}}, nil
		case "recording.get":
			return map[string]any{"recordingId": recordingID, "pageId": "P1", "path": "/tmp/a.mp4", "state": "failed", "failure": map[string]any{"stage": "write", "code": "RecordingFailed", "message": "disk full"}}, nil
		}
		return nil, &rpcError{Code: ErrCodeUnknownMethod, Message: method}
	})
	page := b.Page("P1")
	recording, err := page.Record(context.Background(), "a.mp4", RecordOptions{FPS: 15})
	if err != nil {
		t.Fatalf("Record: %v", err)
	}
	if recording.ID() != recordingID {
		t.Fatalf("recording ID %q, server saw %q", recording.ID(), recordingID)
	}
	artifact, err := recording.Stop(context.Background())
	if err != nil || artifact.Container != "mp4" {
		t.Fatalf("Stop = %+v, %v", artifact, err)
	}
	status, err := recording.Status(context.Background())
	if err != nil || status.State != RecordingFailed || status.Failure.Code != ErrCodeRecordingFailed {
		t.Fatalf("Status = %+v, %v", status, err)
	}
}

func TestSelectValuesSubmitAndDragSendTheirActions(t *testing.T) {
	var kinds []string
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		var request struct {
			OperationID string         `json:"operation_id"`
			Action      map[string]any `json:"action"`
		}
		_ = json.Unmarshal(params, &request)
		if method != "actions.perform" {
			return nil, &rpcError{Code: ErrCodeUnknownMethod, Message: method}
		}
		kinds = append(kinds, request.Action["kind"].(string))
		return verifiedRecord(request.OperationID, "P1"), nil
	})
	ctx := context.Background()
	if _, err := page.SelectValues(ctx, "#size", []string{"s", "m"}); err != nil {
		t.Fatalf("SelectValues: %v", err)
	}
	if _, err := page.Submit(ctx, "form", expectText); err != nil {
		t.Fatalf("Submit: %v", err)
	}
	if _, err := page.Drag(ctx, "#handle", 10, 0, expectText); err != nil {
		t.Fatalf("Drag: %v", err)
	}
	if len(kinds) != 3 || kinds[0] != "select" || kinds[1] != "submit" || kinds[2] != "drag" {
		t.Fatalf("kinds = %v", kinds)
	}
}

func TestFetchBoundedReportsTruncation(t *testing.T) {
	page := newFakePage(t, func(id int64, method string, params json.RawMessage) (any, *rpcError) {
		var request map[string]any
		_ = json.Unmarshal(params, &request)
		if request["max_body"] != float64(4) {
			return nil, &rpcError{Code: ErrCodeInvalidParams, Message: string(params)}
		}
		return map[string]any{"url": "https://x.test", "status": 200, "headers": map[string]string{}, "body": "abcd", "truncated": true, "bytesRead": 4}, nil
	})
	response, err := page.FetchBounded(context.Background(), "https://x.test", FetchOptions{}, 4)
	if err != nil || !response.Truncated || response.Body != "abcd" {
		t.Fatalf("FetchBounded = %+v, %v", response, err)
	}
}
