package eoka

import (
	"bytes"
	"context"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"fmt"
	"net/http"
	"net/http/httptest"
	"os"
	"os/exec"
	"path/filepath"
	"reflect"
	"runtime"
	"strings"
	"sync"
	"testing"
	"time"
)

var releasedBinary = bytes.Repeat([]byte("0123456789abcdef"), 64<<10)

const cutAt = 256 << 10

type reply struct {
	body         []byte
	cutAfter     int
	cut          bool
	ignoresRange bool
	status       int
	hold         chan struct{}
}

type faultyRelease struct {
	mu      sync.Mutex
	replies []reply
	offsets []int
	url     string
}

func (f *faultyRelease) requested() []int {
	f.mu.Lock()
	defer f.mu.Unlock()
	return append([]int{}, f.offsets...)
}

func (f *faultyRelease) next(offset int) reply {
	f.mu.Lock()
	defer f.mu.Unlock()
	f.offsets = append(f.offsets, offset)
	current := f.replies[0]
	if len(f.replies) > 1 {
		f.replies = f.replies[1:]
	}
	if current.body == nil {
		current.body = releasedBinary
	}
	return current
}

func serveFaultyRelease(t *testing.T, replies ...reply) (*faultyRelease, string) {
	t.Helper()
	suffix, err := assetSuffixFor(runtime.GOOS, runtime.GOARCH)
	if err != nil {
		t.Skipf("no prebuilt eoka-server binary for %s/%s", runtime.GOOS, runtime.GOARCH)
	}
	sum := sha256.Sum256(releasedBinary)
	release := &faultyRelease{replies: replies}
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if strings.HasSuffix(r.URL.Path, "/SHA256SUMS") {
			_, _ = fmt.Fprintf(w, "%s  eoka-server-%s\n", hex.EncodeToString(sum[:]), suffix)
			return
		}
		offset := 0
		_, _ = fmt.Sscanf(r.Header.Get("Range"), "bytes=%d-", &offset)
		answer := release.next(offset)
		if answer.status != 0 {
			w.WriteHeader(answer.status)
			return
		}
		if answer.ignoresRange {
			offset = 0
		}
		if offset >= len(answer.body) {
			w.WriteHeader(http.StatusRequestedRangeNotSatisfiable)
			return
		}
		w.Header().Set("Content-Length", fmt.Sprint(len(answer.body)-offset))
		if offset > 0 {
			w.Header().Set("Content-Range", fmt.Sprintf("bytes %d-%d/%d", offset, len(answer.body)-1, len(answer.body)))
			w.WriteHeader(http.StatusPartialContent)
		}
		end := len(answer.body)
		if answer.cut {
			end = offset + answer.cutAfter
		}
		_, _ = w.Write(answer.body[offset:end])
		_ = http.NewResponseController(w).Flush()
		if answer.hold != nil {
			select {
			case <-answer.hold:
			case <-r.Context().Done():
			}
		}
	}))
	t.Cleanup(srv.Close)
	release.url = srv.URL
	withFakeReleaseServer(t, srv)
	cache := t.TempDir()
	withCacheDir(t, cache)
	setForTest(t, &firstDownloadRetry, time.Millisecond)
	return release, cache
}

func setForTest[T any](t *testing.T, variable *T, value T) {
	t.Helper()
	previous := *variable
	*variable = value
	t.Cleanup(func() { *variable = previous })
}

func expectOffsets(t *testing.T, release *faultyRelease, want ...int) {
	t.Helper()
	if got := release.requested(); !reflect.DeepEqual(got, want) {
		t.Fatalf("requested offsets %v, want %v", got, want)
	}
}

func expectInstalled(t *testing.T) {
	t.Helper()
	path, err := ensureServerBinary(context.Background())
	if err != nil {
		t.Fatalf("ensureServerBinary: %v", err)
	}
	if got, err := os.ReadFile(path); err != nil || !bytes.Equal(got, releasedBinary) {
		t.Fatalf("installed %d bytes, %v", len(got), err)
	}
}

func expectFailure(t *testing.T, text string) {
	t.Helper()
	if _, err := ensureServerBinary(context.Background()); !errors.Is(err, CodeLaunchFailed) || !strings.Contains(err.Error(), text) {
		t.Fatalf("ensureServerBinary error = %v, want %q", err, text)
	}
}

func TestDownloadSurvivesBadConnections(t *testing.T) {
	changed := bytes.Repeat([]byte("x"), len(releasedBinary))
	longer := bytes.Repeat([]byte("x"), 2*len(releasedBinary))
	cases := map[string]struct {
		replies []reply
		offsets []int
	}{
		"a cut connection resumes": {
			[]reply{{cut: true, cutAfter: cutAt}, {cut: true, cutAfter: cutAt}, {}}, []int{0, cutAt, 2 * cutAt},
		},
		"a server that ignores Range starts over": {
			[]reply{{cut: true, cutAfter: cutAt}, {ignoresRange: true}}, []int{0, cutAt},
		},
		"a file that changed is downloaded whole": {
			[]reply{{body: changed, cut: true, cutAfter: cutAt}, {}}, []int{0, cutAt, 0},
		},
		"a file that shrank is downloaded whole": {
			[]reply{{body: longer, cut: true, cutAfter: len(releasedBinary) + 1}, {}}, []int{0, len(releasedBinary) + 1, 0},
		},
		"a busy server is asked again": {[]reply{{status: http.StatusServiceUnavailable}, {}}, []int{0, 0}},
	}
	for name, c := range cases {
		t.Run(name, func(t *testing.T) {
			release, _ := serveFaultyRelease(t, c.replies...)
			expectInstalled(t)
			expectOffsets(t, release, c.offsets...)
		})
	}
}

func TestDownloadGivesUp(t *testing.T) {
	wrong := bytes.Repeat([]byte("y"), len(releasedBinary))
	cases := map[string]struct {
		replies []reply
		offsets []int
		text    string
	}{
		"wrong bytes": {[]reply{{body: wrong}}, []int{0}, "checksum mismatch"},
		"wrong ranges and wrong bytes": {
			[]reply{{cut: true, cutAfter: cutAt}, {body: wrong}}, []int{0, cutAt, 0}, "checksum mismatch",
		},
		"a missing asset": {[]reply{{status: http.StatusNotFound}}, []int{0}, "404"},
		"no progress": {
			[]reply{{cut: true, cutAfter: cutAt}, {cut: true}}, []int{0, cutAt, cutAt, cutAt}, "downloading",
		},
	}
	for name, c := range cases {
		t.Run(name, func(t *testing.T) {
			release, _ := serveFaultyRelease(t, c.replies...)
			expectFailure(t, c.text)
			expectOffsets(t, release, c.offsets...)
		})
	}
}

func TestStalledDownloadIsDroppedAndResumed(t *testing.T) {
	setForTest(t, &downloadIdleLimit, time.Second)
	release, _ := serveFaultyRelease(t, reply{cut: true, cutAfter: cutAt, hold: make(chan struct{})}, reply{})
	expectInstalled(t)
	expectOffsets(t, release, 0, cutAt)
}

func TestServerThatNeverAnswersIsTriedOnce(t *testing.T) {
	setForTest(t, &downloadIdleLimit, 500*time.Millisecond)
	release, _ := serveFaultyRelease(t, reply{cut: true, hold: make(chan struct{})})
	expectFailure(t, "no data arrived in time")
	expectOffsets(t, release, 0)
}

const downloadWorkerCache = "EOKA_TEST_DOWNLOAD_WORKER_CACHE"
const downloadWorkerRelease = "EOKA_TEST_DOWNLOAD_WORKER_RELEASE"

func TestDownloadWorker(t *testing.T) {
	cache := os.Getenv(downloadWorkerCache)
	if cache == "" {
		t.Skip("runs only as a child of the shared download tests")
	}
	withCacheDir(t, cache)
	setForTest(t, &releaseBaseURL, os.Getenv(downloadWorkerRelease))
	expectInstalled(t)
}

func startDownloadWorker(t *testing.T, release *faultyRelease, cache string) *exec.Cmd {
	t.Helper()
	worker := exec.Command(os.Args[0], "-test.run=^TestDownloadWorker$")
	worker.Env = append(os.Environ(), downloadWorkerCache+"="+cache, downloadWorkerRelease+"="+release.url)
	worker.Stdout = &bytes.Buffer{}
	if err := worker.Start(); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = worker.Process.Kill() })
	return worker
}

func waitForFirstRequest(t *testing.T, release *faultyRelease) {
	t.Helper()
	for deadline := time.Now().Add(30 * time.Second); len(release.requested()) == 0; time.Sleep(10 * time.Millisecond) {
		if time.Now().After(deadline) {
			t.Fatal("no worker asked for the server")
		}
	}
}

func expectNoLeftovers(t *testing.T, cache string) {
	t.Helper()
	entries, err := os.ReadDir(filepath.Join(cache, "eoka"))
	if err != nil || len(entries) != 3 {
		t.Fatalf("expected the server, its checksum and its lock, found %v, %v", entries, err)
	}
}

func TestEightWorkersShareOneDownload(t *testing.T) {
	hold := make(chan struct{})
	release, cache := serveFaultyRelease(t, reply{cut: true, cutAfter: cutAt, hold: hold}, reply{})
	var workers []*exec.Cmd
	for range 8 {
		workers = append(workers, startDownloadWorker(t, release, cache))
	}
	waitForFirstRequest(t, release)
	close(hold)
	for _, worker := range workers {
		if err := worker.Wait(); err != nil {
			t.Fatalf("%v: %s", err, worker.Stdout)
		}
	}
	expectOffsets(t, release, 0, cutAt)
	expectNoLeftovers(t, cache)
}

func TestKilledWorkerDoesNotBlockTheNext(t *testing.T) {
	release, cache := serveFaultyRelease(t, reply{cut: true, cutAfter: cutAt, hold: make(chan struct{})}, reply{})
	killed := startDownloadWorker(t, release, cache)
	waitForFirstRequest(t, release)
	waiting := startDownloadWorker(t, release, cache)
	_ = killed.Process.Kill()
	_ = killed.Wait()
	if err := waiting.Wait(); err != nil {
		t.Fatalf("%v: %s", err, waiting.Stdout)
	}
	expectOffsets(t, release, 0, 0)
	expectNoLeftovers(t, cache)
}

func TestWaitersStopQueueingOnceTheirDownloadFailed(t *testing.T) {
	dest := filepath.Join(t.TempDir(), "server")
	finish, err := downloadTurn(context.Background(), dest)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(dest+".failed", []byte("an earlier failure"), 0o600); err != nil {
		t.Fatal(err)
	}
	waited := make(chan func(bool), 1)
	ctx := newArrivalContext()
	go func() {
		next, _ := downloadTurn(ctx, dest)
		waited <- next
	}()
	<-ctx.waiting
	finish(true)
	unlocked := <-waited
	locked, err := downloadTurn(context.Background(), dest)
	if err != nil {
		t.Fatal(err)
	}
	held, err := acquireLockOnce(dest + ".lock")
	if err != nil || held {
		t.Fatalf("a caller that came after the failure must take the lock: %v, %v", held, err)
	}
	unlocked(false)
	locked(false)
}

type arrivalContext struct {
	context.Context
	waiting chan struct{}
	once    sync.Once
}

func newArrivalContext() *arrivalContext {
	return &arrivalContext{Context: context.Background(), waiting: make(chan struct{})}
}

func (c *arrivalContext) Done() <-chan struct{} {
	c.once.Do(func() { close(c.waiting) })
	return nil
}

func acquireLockOnce(path string) (bool, error) {
	file, err := os.OpenFile(path, os.O_RDWR, 0o600)
	if err != nil {
		return false, err
	}
	defer file.Close()
	return tryLockFile(file)
}

func TestWaitingForAnotherDownloadHonorsTheContext(t *testing.T) {
	dest := filepath.Join(t.TempDir(), "server")
	finish, err := downloadTurn(context.Background(), dest)
	if err != nil {
		t.Fatal(err)
	}
	defer finish(false)
	ctx, cancel := context.WithTimeout(context.Background(), 50*time.Millisecond)
	defer cancel()
	if _, err := downloadTurn(ctx, dest); !errors.Is(err, context.DeadlineExceeded) || !errors.Is(err, CodeLaunchFailed) {
		t.Fatalf("downloadTurn error = %v", err)
	}
}

func TestUnwritableCacheStillReportsTheInstall(t *testing.T) {
	release, cache := serveFaultyRelease(t, reply{})
	if err := os.WriteFile(filepath.Join(cache, "eoka"), nil, 0o600); err != nil {
		t.Fatal(err)
	}
	expectFailure(t, "creating cache dir")
	expectOffsets(t, release, 0)
}
