package eoka

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"fmt"
	"io"
	"net/http"
	"strings"
	"time"
)

const attemptsWithoutProgress = 4

var (
	maxReleaseAssetBytes = 512 << 20
	downloadIdleLimit    = 60 * time.Second
	firstDownloadRetry   = 500 * time.Millisecond
	errDownloadIdle      = errors.New("no data arrived in time")
	errAssetTooLarge     = errors.New("release asset too large")
)

type downloadStatusError struct {
	code   int
	status string
}

func (e *downloadStatusError) Error() string { return "unexpected status " + e.status }

func permanentDownloadError(err error) bool {
	var status *downloadStatusError
	if !errors.As(err, &status) {
		return errors.Is(err, errAssetTooLarge)
	}
	switch status.code {
	case http.StatusRequestTimeout, http.StatusRequestedRangeNotSatisfiable, http.StatusTooManyRequests:
		return false
	}
	return status.code < 500
}

type releaseBody struct {
	data     []byte
	stitched bool
}

func (b *releaseBody) restart() {
	b.data, b.stitched = b.data[:0], false
}

func (b *releaseBody) receive(ctx context.Context, path string) (err error) {
	ctx, cancel := context.WithCancelCause(ctx)
	defer cancel(nil)
	idle := time.AfterFunc(downloadIdleLimit, func() { cancel(errDownloadIdle) })
	defer idle.Stop()
	defer func() {
		if err != nil && errors.Is(context.Cause(ctx), errDownloadIdle) {
			err = errDownloadIdle
		}
	}()

	req, err := http.NewRequestWithContext(ctx, http.MethodGet, releaseAssetURL(path), nil)
	if err != nil {
		return err
	}
	req.Header.Set("Accept-Encoding", "identity")
	if len(b.data) > 0 {
		req.Header.Set("Range", fmt.Sprintf("bytes=%d-", len(b.data)))
	}
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	switch {
	case resp.StatusCode == http.StatusPartialContent && strings.HasPrefix(resp.Header.Get("Content-Range"), fmt.Sprintf("bytes %d-", len(b.data))):
		b.stitched = true
	case resp.StatusCode == http.StatusOK:
		b.restart()
	default:
		if resp.StatusCode == http.StatusRequestedRangeNotSatisfiable {
			b.restart()
		}
		return &downloadStatusError{resp.StatusCode, resp.Status}
	}
	chunk := make([]byte, 256<<10)
	for {
		n, err := resp.Body.Read(chunk)
		b.data = append(b.data, chunk[:n]...)
		if len(b.data) > maxReleaseAssetBytes {
			return errAssetTooLarge
		}
		if err == io.EOF {
			return nil
		}
		if err != nil {
			return err
		}
		idle.Reset(downloadIdleLimit)
	}
}

func fetchRelease(ctx context.Context, path, wantSum string) ([]byte, error) {
	var body releaseBody
	resume := wantSum != ""
	furthest, stuck := 0, 0
	for {
		started := time.Now()
		if err := body.receive(ctx, path); err != nil {
			if len(body.data) > furthest {
				furthest, stuck = len(body.data), 0
			} else if time.Since(started) >= downloadIdleLimit {
				stuck = attemptsWithoutProgress
			}
			stuck++
			if errors.Is(err, errAssetTooLarge) {
				return nil, launchError(nil, "downloading %s: larger than %d bytes", path, maxReleaseAssetBytes)
			}
			if permanentDownloadError(err) || stuck >= attemptsWithoutProgress {
				return nil, launchError(err, "downloading %s", path)
			}
			if !resume {
				body.restart()
			}
			if waitErr := waitOrDone(ctx, firstDownloadRetry<<(stuck-1)); waitErr != nil {
				return nil, launchError(waitErr, "downloading %s", path)
			}
			continue
		}
		sum := sha256.Sum256(body.data)
		gotSum := hex.EncodeToString(sum[:])
		if wantSum == "" || gotSum == wantSum {
			return body.data, nil
		}
		if !body.stitched {
			return nil, launchError(nil, "checksum mismatch for %s: got %s, want %s", path, gotSum, wantSum)
		}
		resume, furthest, stuck = false, 0, 0
		body.restart()
	}
}

func waitOrDone(ctx context.Context, wait time.Duration) error {
	timer := time.NewTimer(wait)
	defer timer.Stop()
	select {
	case <-timer.C:
		return ctx.Err()
	case <-ctx.Done():
		return ctx.Err()
	}
}
