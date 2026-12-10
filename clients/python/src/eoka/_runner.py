from __future__ import annotations

import asyncio
import threading
from collections.abc import Coroutine
from concurrent.futures import CancelledError as FutureCancelled
from typing import Any, TypeVar

from ._codes import Code
from ._errors import coded

T = TypeVar("T")

CANCEL_SETTLE = 3.0


class Runner:
    def __init__(self) -> None:
        self._loop = asyncio.new_event_loop()
        self._ready = threading.Event()
        self._thread = threading.Thread(target=self._main, name="eoka-sync", daemon=True)
        self._thread.start()
        self._ready.wait()

    def _main(self) -> None:
        asyncio.set_event_loop(self._loop)
        self._loop.call_soon(self._ready.set)
        self._loop.run_forever()
        pending = asyncio.all_tasks(self._loop)
        if pending:
            self._loop.run_until_complete(asyncio.wait(pending, timeout=CANCEL_SETTLE))
        self._loop.close()

    def run(self, coroutine: Coroutine[Any, Any, T]) -> T:
        if threading.current_thread() is self._thread:
            coroutine.close()
            raise coded(Code.INVALID_STATE, "a sync eoka call cannot run inside the eoka-sync thread; use the async API there")
        if not self._loop.is_running() or self._loop.is_closed():
            coroutine.close()
            raise coded(Code.SESSION_CLOSED, "the session is closed; start a new Browser")
        future = asyncio.run_coroutine_threadsafe(coroutine, self._loop)
        try:
            return future.result()
        except FutureCancelled:
            raise KeyboardInterrupt from None
        except BaseException:
            if not future.done():
                future.cancel()
                try:
                    future.result(CANCEL_SETTLE)
                except BaseException:
                    pass
            raise

    def stop(self) -> None:
        if self._loop.is_running():
            self._loop.call_soon_threadsafe(self._loop.stop)
        if threading.current_thread() is not self._thread:
            self._thread.join(CANCEL_SETTLE + 1)
