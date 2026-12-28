//go:build windows

package eoka

import (
	"errors"
	"os"
	"syscall"
	"unsafe"
)

const (
	lockFileFailImmediately = 0x1
	lockFileExclusive       = 0x2
	errorLockViolation      = syscall.Errno(33)
)

var lockFileEx = syscall.NewLazyDLL("kernel32.dll").NewProc("LockFileEx")

func tryLockFile(file *os.File) (bool, error) {
	var firstByte syscall.Overlapped
	locked, _, err := lockFileEx.Call(file.Fd(), lockFileExclusive|lockFileFailImmediately, 0, 1, 0, uintptr(unsafe.Pointer(&firstByte)))
	if locked != 0 {
		return true, nil
	}
	if errors.Is(err, errorLockViolation) || errors.Is(err, syscall.ERROR_IO_PENDING) {
		return false, nil
	}
	return false, err
}
