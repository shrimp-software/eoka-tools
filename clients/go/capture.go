package eoka

import (
	"context"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"path/filepath"
	"strings"
)

// ScreenshotFormat is a screenshot image format.
type ScreenshotFormat string

const (
	// ScreenshotPNG is lossless PNG, the default.
	ScreenshotPNG ScreenshotFormat = "png"
	// ScreenshotJPEG is JPEG at ScreenshotOptions.Quality.
	ScreenshotJPEG ScreenshotFormat = "jpeg"
	// ScreenshotWebP is WebP at ScreenshotOptions.Quality.
	ScreenshotWebP ScreenshotFormat = "webp"
)

// ScreenshotClip is a page region in CSS pixels.
type ScreenshotClip struct {
	// X is the left edge, in CSS pixels.
	X float64 `json:"x"`
	// Y is the top edge, in CSS pixels.
	Y float64 `json:"y"`
	// Width is the region width, in CSS pixels.
	Width float64 `json:"width"`
	// Height is the region height, in CSS pixels.
	Height float64 `json:"height"`
}

// ScreenshotOptions configures ScreenshotWith and ScreenshotToFile. Quality applies
// to JPEG and WebP (1-100); Clip and FullPage are exclusive.
type ScreenshotOptions struct {
	// Format is the image format (default PNG).
	Format ScreenshotFormat
	// Quality is the JPEG or WebP quality, 0 to 100.
	Quality int
	// Clip captures only this region.
	Clip *ScreenshotClip
	// FullPage captures the whole scrollable page.
	FullPage bool
}

// Artifact is a file eoka-server wrote.
type Artifact struct {
	// Path is where the file was written.
	Path string `json:"path"`
	// Bytes is the file size.
	Bytes uint64 `json:"bytes"`
	// MimeType is the file's media type.
	MimeType string `json:"mimeType"`
	// Container is the file format, such as mp4.
	Container string `json:"container,omitempty"`
}

func (o ScreenshotOptions) params() (map[string]any, error) {
	params := map[string]any{}
	if o.Format != "" {
		params["format"] = o.Format
	}
	if o.Quality != 0 {
		if o.Quality < 0 || o.Quality > 100 {
			return nil, invalidArgument("screenshot quality must be between 1 and 100")
		}
		params["quality"] = o.Quality
	}
	if o.Clip != nil {
		if o.FullPage {
			return nil, invalidArgument("a screenshot clip conflicts with FullPage")
		}
		params["clip"] = o.Clip
	}
	if o.FullPage {
		params["full_page"] = true
	}
	return params, nil
}

// ScreenshotWith captures the page with options and returns the encoded image.
func (p *Page) ScreenshotWith(ctx context.Context, options ScreenshotOptions) ([]byte, error) {
	params, err := options.params()
	if err != nil {
		return nil, err
	}
	if err := p.b.t.requireCapability("screenshotOptions"); err != nil {
		return nil, err
	}
	params["inline"] = true
	var res struct {
		DataBase64 string `json:"dataBase64"`
	}
	if err := p.call(ctx, opScreenshot, params, &res); err != nil {
		return nil, err
	}
	data, err := base64.StdEncoding.DecodeString(res.DataBase64)
	if err != nil {
		return nil, sdkError(ClassProtocol, CodeDecodeFailed, err, "decoding screenshot data")
	}
	return data, nil
}

// ScreenshotToFile has eoka-server write the screenshot to path.
func (p *Page) ScreenshotToFile(ctx context.Context, path string, options ScreenshotOptions) (Artifact, error) {
	var artifact Artifact
	params, err := options.params()
	if err != nil {
		return artifact, err
	}
	absolute, err := filepath.Abs(path)
	if err != nil {
		return artifact, invalidArgument("screenshot path %q: %v", path, err)
	}
	if err := p.b.t.requireCapability("screenshotFile"); err != nil {
		return artifact, err
	}
	params["output"] = absolute
	err = p.call(ctx, opScreenshot, params, &artifact)
	return artifact, err
}

// RecordOptions configures a recording; zero fields keep the server defaults.
type RecordOptions struct {
	// FPS is the frame rate, 1 to 120 (server default when zero).
	FPS int
	// MaxWidth caps the video width in pixels (no cap when zero).
	MaxWidth int
	// MaxHeight caps the video height in pixels (no cap when zero).
	MaxHeight int
}

// RecordingState is the lifecycle state of a recording.
type RecordingState string

const (
	// RecordingRunning is capturing frames.
	RecordingRunning RecordingState = "running"
	// RecordingFinalizing has stopped capturing and is writing the file.
	RecordingFinalizing RecordingState = "finalizing"
	// RecordingCompleted wrote its file.
	RecordingCompleted RecordingState = "completed"
	// RecordingCancelled stopped without a file.
	RecordingCancelled RecordingState = "cancelled"
	// RecordingFailed stopped with an error, reported in its Failure.
	RecordingFailed RecordingState = "failed"
)

// RecordingFailure explains why a recording failed and what it left behind.
type RecordingFailure struct {
	// Stage is where the recording failed, such as write or publish.
	Stage string `json:"stage"`
	// Code is the failure's error class.
	Code ErrorClass `json:"code"`
	// Message explains the failure.
	Message string `json:"message"`
	// PartialPath is the incomplete file left behind, if any.
	PartialPath *string `json:"partialPath"`
	// CleanupUncertain reports whether a partial file may remain.
	CleanupUncertain *bool `json:"cleanupUncertain"`
}

// RecordingRecord is the server's record of a recording.
type RecordingRecord struct {
	// RecordingID identifies the recording.
	RecordingID string `json:"recordingId"`
	// PageID is the recorded tab.
	PageID string `json:"pageId"`
	// Path is where the finished video goes.
	Path string `json:"path"`
	// State is where the recording is in its life.
	State RecordingState `json:"state"`
	// Artifact is the finished file, once completed.
	Artifact *Artifact `json:"artifact"`
	// Failure explains a failed recording.
	Failure *RecordingFailure `json:"failure"`
}

// Recording is a running video recording of a page. End it with Stop or Cancel.
type Recording struct {
	id string
	b  *Browser
}

// ID returns the recording's ID.
func (r *Recording) ID() string { return r.id }

// Recording returns a handle on an existing recording by ID, such as one a
// caller kept from Recording.ID, to read its status, stop it or cancel it.
func (b *Browser) Recording(id string) *Recording {
	return &Recording{id: id, b: b}
}

// Record starts recording the page to a video file at path.
func (p *Page) Record(ctx context.Context, path string, options RecordOptions) (*Recording, error) {
	absolute, err := filepath.Abs(path)
	if err != nil {
		return nil, invalidArgument("recording path %q: %v", path, err)
	}
	if err := p.b.t.requireCapability("nativeRecording"); err != nil {
		return nil, err
	}
	id := NewOperationID()
	params := map[string]any{"recordingId": id, "path": absolute}
	for name, value := range map[string]int{"fps": options.FPS, "maxWidth": options.MaxWidth, "maxHeight": options.MaxHeight} {
		if value < 0 {
			return nil, invalidArgument("recording %s must not be negative", name)
		}
		if value != 0 {
			params[name] = value
		}
	}
	var record RecordingRecord
	if err := p.call(ctx, "recording.start", params, &record); err != nil {
		return nil, err
	}
	if record.State == RecordingFailed || record.State == RecordingCancelled {
		return nil, record.failure(id)
	}
	return &Recording{id: id, b: p.b}, nil
}

// Status returns the recording's current record.
func (r *Recording) Status(ctx context.Context) (RecordingRecord, error) {
	return r.call(ctx, "recording.get")
}

// Stop finishes the recording and returns the video file.
func (r *Recording) Stop(ctx context.Context) (Artifact, error) {
	record, err := r.call(ctx, "recording.stop")
	if err != nil {
		return Artifact{}, err
	}
	if record.State != RecordingCompleted || record.Artifact == nil {
		return Artifact{}, record.failure(r.id)
	}
	return *record.Artifact, nil
}

// Cancel stops the recording and discards the video.
func (r *Recording) Cancel(ctx context.Context) (RecordingRecord, error) {
	return r.call(ctx, "recording.cancel")
}

func (r *Recording) call(ctx context.Context, method string) (RecordingRecord, error) {
	var record RecordingRecord
	if err := r.b.t.requireCapability("nativeRecording"); err != nil {
		return record, err
	}
	err := r.b.t.call(ctx, method, map[string]any{"recordingId": r.id}, &record)
	return record, err
}

func (record RecordingRecord) failure(id string) error {
	failure := &Error{Class: ClassRecordingInvalidState, Message: fmt.Sprintf("recording %s is %s; no completed artifact was published", id, record.State)}
	if record.Failure != nil {
		failure.Class, failure.Message = record.Failure.Code, record.Failure.Message
	}
	failure.Detail = &ErrorDetail{Code: snakeCode(failure.Class), Message: failure.Message}
	data := map[string]any{"recordingId": id, "recording": record, "path": record.Path}
	if record.Failure != nil && record.Failure.PartialPath != nil {
		data["partialPath"] = *record.Failure.PartialPath
	}
	failure.Data, _ = json.Marshal(data)
	return failure
}

func snakeCode(class ErrorClass) Code {
	var out strings.Builder
	for i, r := range string(class) {
		if r >= 'A' && r <= 'Z' {
			if i > 0 {
				out.WriteByte('_')
			}
			r += 'a' - 'A'
		}
		out.WriteRune(r)
	}
	return Code(out.String())
}
