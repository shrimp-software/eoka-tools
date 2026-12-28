package eoka

import (
	"bytes"
	"context"
	"fmt"
	"os"
	"path/filepath"
	"time"
)

const (
	downloadLockPoll = 100 * time.Millisecond
	downloadLockWait = 10 * time.Minute
)

func downloadTurn(ctx context.Context, dest string) (finish func(failed bool), err error) {
	failure := dest + ".failed"
	earlier, _ := os.ReadFile(failure)
	lock, err := acquireDownloadLock(ctx, dest+".lock")
	if err != nil {
		return nil, err
	}
	if lock != nil {
		if latest, err := os.ReadFile(failure); err == nil && !bytes.Equal(latest, earlier) {
			_ = lock.Close()
			lock = nil
		}
	}
	return func(failed bool) {
		if lock == nil {
			return
		}
		if failed {
			_ = os.WriteFile(failure, []byte(fmt.Sprintf("%d %d\n", os.Getpid(), time.Now().UnixNano())), 0o600)
		} else {
			_ = os.Remove(failure)
		}
		_ = lock.Close()
	}, nil
}

func acquireDownloadLock(ctx context.Context, path string) (*os.File, error) {
	_ = os.MkdirAll(filepath.Dir(path), 0o700)
	file, err := os.OpenFile(path, os.O_RDWR|os.O_CREATE, 0o600)
	if err != nil {
		return nil, nil
	}
	deadline := time.Now().Add(downloadLockWait)
	for time.Now().Before(deadline) {
		held, err := tryLockFile(file)
		if held {
			return file, nil
		}
		if err != nil {
			break
		}
		if err := waitOrDone(ctx, downloadLockPoll); err != nil {
			_ = file.Close()
			return nil, launchError(err, "waiting for another process to download eoka-server")
		}
	}
	_ = file.Close()
	return nil, nil
}
