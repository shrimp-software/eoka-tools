//go:build !linux && !darwin && !windows

package eoka

import (
	"errors"
	"os"
)

func tryLockFile(*os.File) (bool, error) {
	return false, errors.ErrUnsupported
}
