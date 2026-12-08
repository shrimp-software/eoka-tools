//go:build unix

package eoka

import (
	"context"
	"os"
	"os/exec"
	"strconv"
	"syscall"
	"testing"
	"time"
)

func TestReliabilityForcedKillTakesChromeWithIt(t *testing.T) {
	serverPath := os.Getenv("EOKA_RELIABILITY_SERVER")
	if serverPath == "" {
		t.Skip("set EOKA_RELIABILITY_SERVER and EOKA_RELIABILITY_CHROME")
	}
	ctx, cancel := context.WithTimeout(context.Background(), 60*time.Second)
	defer cancel()
	browser, err := Launch(ctx, WithServerPath(serverPath), WithExecutablePath(os.Getenv("EOKA_RELIABILITY_CHROME")), WithHeadless(true))
	if err != nil {
		t.Fatal(err)
	}
	defer browser.Close(context.Background())
	group := browser.cmd.Process.Pid
	if err := syscall.Kill(-group, 0); err != nil {
		t.Fatalf("eoka-server must lead its own process group: %v", err)
	}
	browser.killProcess()
	live := func() string {
		out, _ := exec.Command("sh", "-c", "ps -eo pid=,pgid=,stat=,comm= | awk '$2=="+strconv.Itoa(group)+" && $3 !~ /^Z/'").Output()
		return string(out)
	}
	deadline := time.Now().Add(10 * time.Second)
	for left := live(); left != ""; left = live() {
		if time.Now().After(deadline) {
			t.Fatalf("Chrome outlived a forced kill of eoka-server:\n%s", left)
		}
		time.Sleep(50 * time.Millisecond)
	}
}
