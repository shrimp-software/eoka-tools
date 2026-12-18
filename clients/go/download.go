package eoka

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"time"
)

const serverReleaseVersion = "0.64.3"

const defaultReleaseBaseURL = "https://github.com/shrimp-software/eoka-tools/releases/download"

var maxReleaseAssetBytes = 512 << 20

var releaseBaseURL = defaultReleaseBaseURL
var userCacheDir = os.UserCacheDir

func assetSuffixFor(goos, goarch string) (string, error) {
	switch goos {
	case "linux":
		if goarch != "amd64" && goarch != "arm64" {
			return "", launchError(nil, "no prebuilt eoka-server binary for linux/%s", goarch)
		}
		return "linux-" + goarch, nil
	case "darwin":
		if goarch != "amd64" && goarch != "arm64" {
			return "", launchError(nil, "no prebuilt eoka-server binary for darwin/%s", goarch)
		}
		return "darwin-" + goarch, nil
	case "windows":
		if goarch != "amd64" {
			return "", launchError(nil, "no prebuilt eoka-server binary for windows/%s", goarch)
		}
		return "windows-amd64.exe", nil
	default:
		return "", launchError(nil, "no prebuilt eoka-server binary for %s/%s", goos, goarch)
	}
}

func releaseAssetURL(path string) string {
	return fmt.Sprintf("%s/v%s/%s", releaseBaseURL, serverReleaseVersion, path)
}

func fetchRelease(ctx context.Context, path string) ([]byte, error) {
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, releaseAssetURL(path), nil)
	if err != nil {
		return nil, err
	}
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		return nil, launchError(err, "downloading %s", path)
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		return nil, launchError(nil, "downloading %s: unexpected status %s", path, resp.Status)
	}
	data, err := io.ReadAll(io.LimitReader(resp.Body, int64(maxReleaseAssetBytes)+1))
	if err != nil {
		return nil, launchError(err, "downloading %s", path)
	}
	if len(data) > maxReleaseAssetBytes {
		return nil, launchError(nil, "downloading %s: larger than %d bytes", path, maxReleaseAssetBytes)
	}
	return data, nil
}

func checksumFor(checksums []byte, asset string) (string, error) {
	for _, line := range strings.Split(string(checksums), "\n") {
		fields := strings.Fields(line)
		if len(fields) == 2 && fields[1] == asset {
			return fields[0], nil
		}
	}
	return "", launchError(nil, "no checksum entry for %s", asset)
}

func ensureServerBinary(ctx context.Context) (string, error) {
	suffix, err := assetSuffixFor(runtime.GOOS, runtime.GOARCH)
	if err != nil {
		return "", err
	}
	asset := "eoka-server-" + suffix

	cacheDir, err := userCacheDir()
	if err != nil {
		return "", launchError(err, "locating user cache dir")
	}
	dest := filepath.Join(cacheDir, "eoka", "eoka-server-"+serverReleaseVersion+"-"+suffix)

	if cachedBinaryVerified(dest) {
		markUsed(dest)
		pruneUnusedServers(filepath.Dir(dest), suffix, dest)
		return dest, nil
	}

	checksums, err := fetchRelease(ctx, "SHA256SUMS")
	if err != nil {
		return "", err
	}
	wantSum, err := checksumFor(checksums, asset)
	if err != nil {
		return "", err
	}

	data, err := fetchRelease(ctx, asset)
	if err != nil {
		return "", err
	}

	sum := sha256.Sum256(data)
	gotSum := hex.EncodeToString(sum[:])
	if gotSum != wantSum {
		return "", launchError(nil, "checksum mismatch for %s: got %s, want %s", asset, gotSum, wantSum)
	}

	if err := os.MkdirAll(filepath.Dir(dest), 0o700); err != nil {
		return "", launchError(err, "creating cache dir")
	}
	if err := installExecutable(dest, data); err != nil {
		return "", launchError(err, "installing downloaded binary")
	}
	if err := os.WriteFile(dest+".sha256", []byte(gotSum+"\n"), 0o600); err != nil {
		return "", launchError(err, "recording the downloaded binary's checksum")
	}
	pruneUnusedServers(filepath.Dir(dest), suffix, dest)
	return dest, nil
}

const unusedServerAge = 7 * 24 * time.Hour

func markUsed(dest string) {
	now := time.Now()
	_ = os.Chtimes(dest+".sha256", now, now)
}

func pruneUnusedServers(dir, suffix, keep string) {
	entries, err := os.ReadDir(dir)
	if err != nil {
		return
	}
	for _, entry := range entries {
		name := entry.Name()
		if !strings.HasPrefix(name, "eoka-server-") || !strings.HasSuffix(name, "-"+suffix) {
			continue
		}
		binary := filepath.Join(dir, name)
		if binary == keep {
			continue
		}
		used, err := os.Stat(binary + ".sha256")
		if err != nil {
			used, err = os.Stat(binary)
		}
		if err != nil || time.Since(used.ModTime()) < unusedServerAge {
			continue
		}
		if os.Remove(binary) == nil {
			_ = os.Remove(binary + ".sha256")
		}
	}
}

func cachedBinaryVerified(dest string) bool {
	want, err := os.ReadFile(dest + ".sha256")
	if err != nil {
		return false
	}
	data, err := os.ReadFile(dest)
	if err != nil {
		return false
	}
	sum := sha256.Sum256(data)
	return hex.EncodeToString(sum[:]) == strings.TrimSpace(string(want))
}

func installExecutable(dest string, data []byte) error {
	tmp, err := os.CreateTemp(filepath.Dir(dest), filepath.Base(dest)+".*.tmp")
	if err != nil {
		return err
	}
	committed := false
	defer func() {
		if !committed {
			_ = tmp.Close()
			_ = os.Remove(tmp.Name())
		}
	}()
	if _, err := tmp.Write(data); err != nil {
		return err
	}
	if err := tmp.Chmod(0o700); err != nil {
		return err
	}
	if err := tmp.Close(); err != nil {
		return err
	}
	if err := os.Rename(tmp.Name(), dest); err != nil {
		if info, statErr := os.Stat(dest); statErr == nil && info.Mode().IsRegular() {
			return nil
		}
		return err
	}
	committed = true
	return nil
}
