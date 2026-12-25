//go:build windows

package eoka

import (
	"os/exec"
	"strconv"
)

func ownProcessGroup(*exec.Cmd) {}

func killProcessTree(cmd *exec.Cmd) {
	_ = exec.Command("taskkill", "/T", "/F", "/PID", strconv.Itoa(cmd.Process.Pid)).Run()
	_ = cmd.Process.Kill()
}
