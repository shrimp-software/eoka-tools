//go:build unix

package eoka

import (
	"bufio"
	"context"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"strconv"
	"strings"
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

func TestReliabilityKilledSDKProcessLeavesNoServerOrChrome(t *testing.T) {
	serverPath := os.Getenv("EOKA_RELIABILITY_SERVER")
	if os.Getenv("EOKA_KILL_HELPER") == "1" {
		ctx := context.Background()
		browser, err := Launch(ctx, WithServerPath(serverPath), WithExecutablePath(os.Getenv("EOKA_RELIABILITY_CHROME")), WithHeadless(true))
		if err != nil {
			fmt.Println("error", err)
			os.Exit(1)
		}
		if _, err := browser.NewPage(ctx, "about:blank"); err != nil {
			fmt.Println("error", err)
			os.Exit(1)
		}
		fmt.Println("group", browser.cmd.Process.Pid)
		select {}
	}
	if serverPath == "" {
		t.Skip("set EOKA_RELIABILITY_SERVER and EOKA_RELIABILITY_CHROME")
	}
	helper := exec.Command(os.Args[0], "-test.run=^TestReliabilityKilledSDKProcessLeavesNoServerOrChrome$", "-test.v=false")
	helper.Env = append(os.Environ(), "EOKA_KILL_HELPER=1")
	stdout, err := helper.StdoutPipe()
	if err != nil {
		t.Fatal(err)
	}
	if err := helper.Start(); err != nil {
		t.Fatal(err)
	}
	defer func() { _ = helper.Process.Kill(); _ = helper.Wait() }()
	lines := bufio.NewScanner(stdout)
	group := 0
	deadline := time.AfterFunc(60*time.Second, func() { _ = helper.Process.Kill() })
	for group == 0 && lines.Scan() {
		if pid, found := strings.CutPrefix(lines.Text(), "group "); found {
			group, _ = strconv.Atoi(pid)
		} else if strings.HasPrefix(lines.Text(), "error ") {
			t.Fatal(lines.Text())
		}
	}
	deadline.Stop()
	if group == 0 {
		t.Fatal("the helper never reported its eoka-server")
	}
	live := func() string {
		out, _ := exec.Command("sh", "-c", "ps -eo pid=,pgid=,stat=,comm= | awk '$2=="+strconv.Itoa(group)+" && $3 !~ /^Z/'").Output()
		return string(out)
	}
	if live() == "" {
		t.Fatal("eoka-server was not running before the kill")
	}
	if err := helper.Process.Signal(syscall.SIGKILL); err != nil {
		t.Fatal(err)
	}
	_ = helper.Wait()
	until := time.Now().Add(15 * time.Second)
	for left := live(); left != ""; left = live() {
		if time.Now().After(until) {
			_ = syscall.Kill(-group, syscall.SIGKILL)
			t.Fatalf("eoka-server or Chrome outlived a SIGKILL of the SDK process:\n%s", left)
		}
		time.Sleep(50 * time.Millisecond)
	}
}

func TestReliabilityKilledChromeIsBrowserLost(t *testing.T) {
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
	page, err := browser.NewPage(ctx, "about:blank")
	if err != nil {
		t.Fatal(err)
	}
	if out, err := exec.Command("pkill", "-KILL", "-P", strconv.Itoa(browser.cmd.Process.Pid)).CombinedOutput(); err != nil {
		t.Fatalf("killing Chrome: %v %s", err, out)
	}
	deadline := time.Now().Add(10 * time.Second)
	for {
		_, err = page.Title(ctx)
		if errors.Is(err, CodeBrowserLost) || time.Now().After(deadline) {
			break
		}
		time.Sleep(50 * time.Millisecond)
	}
	if !errors.Is(err, CodeBrowserLost) || !errors.Is(err, ClassOperation) {
		t.Fatalf("a read on a killed Chrome must be browser_lost, got %v", err)
	}
	if _, err := browser.NewPage(ctx, "about:blank"); !errors.Is(err, CodeBrowserLost) {
		t.Fatalf("NewPage on a killed Chrome must be browser_lost, got %v", err)
	}
	if err := browser.Close(ctx); err != nil {
		t.Fatalf("Close after Chrome died: %v", err)
	}
}
