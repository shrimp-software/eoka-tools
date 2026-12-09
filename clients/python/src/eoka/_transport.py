from __future__ import annotations

import asyncio
import json
from collections.abc import Callable
from dataclasses import dataclass, field
from typing import Any, Protocol, cast

from ._codes import Code, ErrorClass
from ._errors import EokaError, RequestState, as_mapping, coded
from ._timing import DEFAULT_CALL_TIMEOUT, SERVER_GRACE, requested_server_wait

MAX_MESSAGE_BYTES = 32 * 1024 * 1024
MAX_IN_FLIGHT = 128
MAX_REQUEST_ID = 2**53 - 1
UNBOUNDED_METHODS = frozenset({"server.shutdown", "browser.close"})
UNCANCELLABLE_PREFIXES = ("server.", "browser.", "requests.")
UNCANCELLABLE_METHODS = frozenset({"actions.perform", "agent.step"})
CANCEL_REQUEST_TIMEOUT = 5.0


class Writer(Protocol):
    def write(self, data: bytes) -> None: ...

    async def drain(self) -> None: ...

    def close(self) -> None: ...


def to_wire(value: Any) -> Any:
    wire = getattr(value, "_wire", None)
    if callable(wire):
        return wire()
    if isinstance(value, dict):
        entries = cast("dict[Any, Any]", value)
        return {str(key): to_wire(item) for key, item in entries.items()}
    if isinstance(value, list | tuple):
        items = cast("list[Any] | tuple[Any, ...]", value)
        return [to_wire(item) for item in items]
    return value


@dataclass
class _Pending:
    future: asyncio.Future[Any]
    sent: bool = False


@dataclass
class Transport:
    reader: asyncio.StreamReader
    writer: Writer
    default_timeout: float | None = DEFAULT_CALL_TIMEOUT
    on_failure: Callable[[EokaError], None] | None = None
    methods: frozenset[str] | None = None
    capabilities: frozenset[str] = frozenset()
    message_limit: int = MAX_MESSAGE_BYTES
    in_flight_limit: int = MAX_IN_FLIGHT
    lose_reply: Callable[[str], bool] | None = None
    _pending: dict[int, _Pending] = field(default_factory=dict[int, "_Pending"])
    _abandoned: set[int] = field(default_factory=set[int])
    _next_id: int = 0
    _closed: EokaError | None = None
    _slots: asyncio.Condition = field(default_factory=asyncio.Condition)
    _write_lock: asyncio.Lock = field(default_factory=asyncio.Lock)
    _reader_task: asyncio.Task[None] | None = None
    _cancellations: set[asyncio.Task[None]] = field(default_factory=set[asyncio.Task[None]])

    def start(self) -> None:
        self._reader_task = asyncio.get_running_loop().create_task(self._read_loop())

    @property
    def closed(self) -> EokaError | None:
        return self._closed

    def require_capability(self, capability: str) -> None:
        if capability not in self.capabilities:
            raise coded(Code.CAPABILITY_UNAVAILABLE, f"eoka-server does not advertise the {capability} capability; use a newer eoka-server")

    def supports(self, method: str) -> bool:
        return self.methods is None or method in self.methods

    async def call(self, method: str, params: Any = None, *, timeout: float | None = None) -> Any:
        limit = timeout
        if limit is None and method not in UNBOUNDED_METHODS and self.default_timeout is not None:
            wait = requested_server_wait(method, params)
            limit = max(self.default_timeout, wait + SERVER_GRACE) if wait > 0 else self.default_timeout
        if self._closed is not None:
            raise self._unsent(self._closed)
        if not self.supports(method):
            raise coded(Code.UNKNOWN_METHOD, f"eoka-server does not advertise {method}")
        try:
            data = json.dumps(
                {"id": 0, "method": method, "params": to_wire(params if params is not None else {})}, ensure_ascii=False, separators=(",", ":"), allow_nan=False
            )
        except (TypeError, ValueError) as error:
            raise coded(Code.INVALID_PARAMS, f"the {method} request cannot be encoded as JSON: {error}") from error
        loop = asyncio.get_running_loop()
        deadline = None if limit is None else loop.time() + limit
        request_id: int | None = None
        pending: _Pending | None = None
        try:
            async with asyncio.timeout_at(deadline):
                request_id, pending = await self._admit(loop)
                encoded = (data.replace('"id":0', f'"id":{request_id}', 1) + "\n").encode()
                if len(encoded) - 1 > self.message_limit:
                    raise coded(Code.MESSAGE_TOO_LARGE, f"the {method} request is {len(encoded) - 1} bytes, over the negotiated limit of {self.message_limit}")
                async with self._write_lock:
                    if self._closed is not None:
                        raise self._unsent(self._closed)
                    pending.sent = True
                    try:
                        self.writer.write(encoded)
                        await self.writer.drain()
                    except (ConnectionError, OSError, RuntimeError) as error:
                        failure = self._session_error(f"writing to eoka-server failed: {error}")
                        self.fail(failure)
                        raise failure from error
                reply = await asyncio.shield(pending.future)
                if self.lose_reply is not None and self.lose_reply(method):
                    await asyncio.sleep(limit if limit is not None else 3600)
        except TimeoutError as error:
            sent = pending is not None and pending.sent
            self._abandon(request_id, pending)
            if sent:
                self._cancel_on_server(request_id, method)
            raise EokaError(
                ErrorClass.DEADLINE_EXCEEDED,
                f"{method} got no reply within {limit:g}s" if sent else f"{method} was not sent within {limit:g}s",
                code=Code.DEADLINE_EXCEEDED,
                request_state=RequestState.MAY_HAVE_BEEN_SENT if sent else RequestState.NOT_SENT,
            ) from error
        except BaseException as error:
            self._abandon(request_id, pending)
            if pending is not None and pending.sent and not isinstance(error, EokaError):
                self._cancel_on_server(request_id, method)
            if isinstance(error, EokaError) and pending is not None and not pending.sent and error.request_state != RequestState.NOT_SENT:
                raise self._unsent(error) from error
            raise
        if "error" in reply:
            raw = reply["error"]
            raise EokaError(str(raw["code"]), str(raw["message"]), data=raw.get("data"), request_state=RequestState.ACKNOWLEDGED)
        return reply["result"]

    async def _admit(self, loop: asyncio.AbstractEventLoop) -> tuple[int, _Pending]:
        async with self._slots:
            while len(self._pending) + len(self._abandoned) >= self.in_flight_limit and self._closed is None:
                await self._slots.wait()
            if self._closed is not None:
                raise self._unsent(self._closed)
            if self._next_id >= MAX_REQUEST_ID:
                raise coded(Code.INTERNAL, "safe request IDs are exhausted; start a new Browser")
            self._next_id += 1
            pending = _Pending(loop.create_future())
            self._pending[self._next_id] = pending
            return self._next_id, pending

    def _cancel_on_server(self, request_id: int | None, method: str) -> None:
        if request_id is None or method in UNCANCELLABLE_METHODS or method.startswith(UNCANCELLABLE_PREFIXES):
            return
        if "requestCancellation" not in self.capabilities or self._closed is not None:
            return

        async def cancel() -> None:
            try:
                await self.call("requests.cancel", {"requestId": request_id}, timeout=CANCEL_REQUEST_TIMEOUT)
            except EokaError:
                pass

        task = asyncio.get_running_loop().create_task(cancel())
        self._cancellations.add(task)
        task.add_done_callback(self._cancellations.discard)

    def _abandon(self, request_id: int | None, pending: _Pending | None) -> None:
        if request_id is None or pending is None or self._pending.get(request_id) is not pending:
            return
        del self._pending[request_id]
        if pending.sent and self._closed is None:
            self._abandoned.add(request_id)
        else:
            self._free_slot()
        if not pending.future.done():
            pending.future.cancel()

    def _free_slot(self) -> None:
        async def notify() -> None:
            async with self._slots:
                self._slots.notify_all()

        try:
            asyncio.get_running_loop().create_task(notify())
        except RuntimeError:
            pass

    def _unsent(self, error: EokaError) -> EokaError:
        if error.request_state == RequestState.NOT_SENT:
            return error
        clone = EokaError(error.error_class, error.message, code=error.code, data=error.data, request_state=RequestState.NOT_SENT)
        clone.__cause__ = error
        return clone

    def _session_error(self, message: str) -> EokaError:
        return EokaError(
            ErrorClass.TRANSPORT, f"the eoka-server session ended: {message}", code=Code.SESSION_CLOSED, request_state=RequestState.MAY_HAVE_BEEN_SENT
        )

    def fail(self, error: EokaError) -> None:
        if self._closed is not None:
            return
        self._closed = error
        for pending in self._pending.values():
            if not pending.future.done():
                pending.future.set_exception(error)
                pending.future.exception()
        self._pending.clear()
        self._abandoned.clear()
        self._free_slot()
        try:
            self.writer.close()
        except (OSError, RuntimeError):
            pass
        if self.on_failure is not None:
            self.on_failure(error)

    def shutdown(self) -> None:
        self.fail(EokaError(ErrorClass.TRANSPORT, "the session is closed; start a new Browser", code=Code.SESSION_CLOSED, request_state=RequestState.NOT_SENT))

    async def _read_loop(self) -> None:
        while self._closed is None:
            try:
                line = await self.reader.readuntil(b"\n")
            except asyncio.LimitOverrunError:
                self.fail(coded(Code.MESSAGE_TOO_LARGE, "a reply exceeds the negotiated message limit", request_state=RequestState.MAY_HAVE_BEEN_SENT))
                return
            except asyncio.IncompleteReadError as error:
                self.fail(self._session_error("eoka-server closed its output mid-message" if error.partial else "eoka-server exited"))
                return
            except (ConnectionError, OSError) as error:
                self.fail(self._session_error(f"reading from eoka-server failed: {error}"))
                return
            if len(line) - 1 > self.message_limit:
                self.fail(coded(Code.MESSAGE_TOO_LARGE, "a reply exceeds the negotiated message limit", request_state=RequestState.MAY_HAVE_BEEN_SENT))
                return
            problem = self._handle(line[:-1])
            if problem is not None:
                self.fail(self._session_error(problem))
                return

    def _handle(self, line: bytes) -> str | None:
        try:
            envelope = json.loads(line.decode("utf-8"))
        except UnicodeDecodeError:
            return "eoka-server sent invalid UTF-8"
        except ValueError:
            return "eoka-server sent a malformed reply"
        envelope = as_mapping(envelope)
        if envelope is None:
            return "eoka-server sent a malformed reply"
        request_id = envelope.get("id")
        if isinstance(request_id, bool) or not isinstance(request_id, int) or not 0 < request_id <= MAX_REQUEST_ID:
            return "eoka-server sent an invalid reply ID"
        if ("result" in envelope) == ("error" in envelope):
            return "a reply must hold exactly one of result or error"
        if "error" in envelope:
            error = as_mapping(envelope["error"])
            if error is None or not isinstance(error.get("code"), str) or not error["code"] or not isinstance(error.get("message"), str):
                return "eoka-server sent a malformed error"
        pending = self._pending.pop(request_id, None)
        if pending is not None and pending.sent:
            self._free_slot()
            if not pending.future.done():
                pending.future.set_result(envelope)
            return None
        if request_id in self._abandoned:
            self._abandoned.discard(request_id)
            self._free_slot()
            return None
        if pending is not None:
            self._pending[request_id] = pending
        return f"eoka-server sent an unknown or duplicate reply ID {request_id}"
