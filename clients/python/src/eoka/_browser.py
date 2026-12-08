from __future__ import annotations

import asyncio
import math
import os
from collections.abc import Generator, Mapping, Sequence
from dataclasses import dataclass
from datetime import datetime
from types import TracebackType
from typing import Any, Self
from urllib.parse import urlsplit

from ._codes import Code, ErrorClass
from ._errors import EokaError, RequestState, coded, fields_of, invalid
from ._expectations import Expectation
from ._page import Page
from ._recording import Recording
from ._records import BrowserOwnership, BrowserSessionInfo, OperationRecord, ProtocolVersion, ServerInfo, TabInfo, TransportLimits, decode
from ._server import ServerProcess, Source, resolve_server, spawn
from ._session import Session
from ._timing import DEFAULT_CALL_TIMEOUT, DEFAULT_WAIT_TIMEOUT, MAX_WAIT, SERVER_GRACE, millis, scale_factor, seconds
from ._transport import MAX_IN_FLIGHT, MAX_MESSAGE_BYTES, Transport
from ._version import __version__

PROTOCOL = {"major": 4, "minor": 0}
CLOSE_GRACE = 45.0


@dataclass(frozen=True, slots=True)
class AutoSolveCloudflare:
    """Have the server watch every tab and solve full-page Cloudflare challenges."""

    interval: float = 0.5
    """How often to look for a challenge, in seconds (0.1 to 60)."""
    timeout: float = 30.0
    """How long to try one challenge, in seconds (at most 120)."""

    def _wire(self) -> dict[str, int]:
        interval = seconds(self.interval, "AutoSolveCloudflare.interval", maximum=60, minimum=0.1)
        timeout = seconds(self.timeout, "AutoSolveCloudflare.timeout", maximum=120)
        return {"intervalMs": millis(interval), "timeoutMs": millis(timeout)}


def _cloudflare(value: bool | AutoSolveCloudflare) -> dict[str, int] | None:
    if value is True:
        return AutoSolveCloudflare()._wire()
    if isinstance(value, AutoSolveCloudflare):
        return value._wire()
    if value is False or value is None:
        return None
    raise invalid(f"auto_solve_cloudflare must be a bool or AutoSolveCloudflare, got {type(value).__name__}")


def _absolute(value: str | os.PathLike[str] | None, name: str) -> str | None:
    if value is None:
        return None
    path = os.fspath(value)
    if not os.path.isabs(path):
        raise invalid(f"{name} must be an absolute path, got {path!r}")
    return path


def _proxy(value: str) -> dict[str, str]:
    parts = urlsplit(value)
    if parts.scheme not in ("socks5", "http"):
        raise invalid("proxy must use socks5:// or http://")
    try:
        port = parts.port
    except ValueError as error:
        raise invalid("proxy has an invalid port") from error
    if not parts.hostname or port is None:
        raise invalid("proxy must include a host and port")
    if parts.path not in ("", "/") or parts.query or parts.fragment:
        raise invalid("proxy cannot include a path, query or fragment")
    username = parts.username or ""
    password = parts.password or ""
    if bool(username) != bool(password):
        raise invalid("proxy credentials need both a username and a password")
    host = f"[{parts.hostname}]" if ":" in parts.hostname else parts.hostname
    return {"server": f"{parts.scheme}://{host}:{port}", "username": username, "password": password}


def _viewport(value: tuple[int, int]) -> tuple[int, int]:
    if not isinstance(value, tuple) or len(value) != 2:
        raise invalid("viewport is a (width, height) tuple")
    for side in value:
        if isinstance(side, bool) or not isinstance(side, int) or not 0 < side <= 2_147_483_647:
            raise invalid("viewport dimensions must be ints from 1 to 2147483647")
    return value


def _connect_endpoint(endpoint: str) -> None:
    parts = urlsplit(endpoint)
    tail = parts.path.removeprefix("/devtools/browser/")
    if (
        parts.scheme != "ws"
        or not parts.hostname
        or parts.username
        or parts.password
        or parts.query
        or parts.fragment
        or not parts.path.startswith("/devtools/browser/")
        or not tail
        or "/" in tail
    ):
        raise invalid("connect needs a ws://host:port/devtools/browser/<id> endpoint; http:// discovery URLs, page endpoints and wss:// are not supported")


class Browser:
    """A running eoka-server session driving one Chrome.

    Start one with ``eoka.launch`` or ``eoka.connect`` and end it with ``close`` (or
    ``async with``). A session is bound to the event loop that started it. ``close`` stops
    eoka-server, and Chrome too when eoka launched it; a connected Chrome keeps running.
    """

    _session: Session
    _process: ServerProcess
    _info: ServerInfo
    _session_info: BrowserSessionInfo
    _closing: asyncio.Task[None] | None

    def __init__(self, *args: object, **kwargs: object) -> None:
        """Not for applications: start a browser with ``eoka.launch`` or ``eoka.connect``."""
        raise TypeError("start a Browser with eoka.launch() or eoka.connect()")

    @classmethod
    def _create(cls, session: Session, process: ServerProcess, info: ServerInfo, session_info: BrowserSessionInfo) -> Browser:
        browser = cls.__new__(cls)
        browser._session = session
        browser._process = process
        browser._info = info
        browser._session_info = session_info
        browser._closing = None
        return browser

    @property
    def server_info(self) -> ServerInfo:
        """What eoka-server reported at startup: versions, methods, capabilities and limits."""
        return self._info

    @property
    def session_info(self) -> BrowserSessionInfo:
        """Who owns Chrome (``OWNED`` when eoka launched it) and Chrome's version."""
        return self._session_info

    @property
    def closed(self) -> bool:
        """Whether the session has ended, by ``close`` or because eoka-server went away."""
        return self._closing is not None or self._session.transport.closed is not None

    def __repr__(self) -> str:
        """The browser's ownership and version."""
        return f"Browser({self._session_info.ownership.value}, {self._session_info.browser_version!r})"

    async def __aenter__(self) -> Self:
        """Returns the browser; leaving the block closes it."""
        return self

    async def __aexit__(self, kind: type[BaseException] | None, error: BaseException | None, traceback: TracebackType | None) -> None:
        """Closes the browser."""
        await self.close()

    async def new_page(
        self,
        url: str | None = None,
        *,
        referrer: str | None = None,
        headers: Mapping[str, str] | None = None,
        expect: Expectation | None = None,
        timeout: float | None = None,
    ) -> Page:
        """Opens a tab and, with ``url``, navigates it like ``Page.goto``.

        When the navigation fails the tab is closed and the navigation error raised. If the
        call is cancelled while the tab is being created, the late tab is closed in the
        background and ``close`` reports any failure to close it.
        """
        if url is None and (referrer is not None or headers is not None or expect is not None or timeout is not None):
            raise invalid("referrer, headers, expect and timeout apply to the navigation; pass a url too")
        creation = asyncio.get_running_loop().create_task(self._session.call("browser.new_page", {}))
        try:
            result = await asyncio.shield(creation)
        except asyncio.CancelledError:
            self._session.track(asyncio.get_running_loop().create_task(self._close_late_tab(creation)))
            raise
        page_id = fields_of(result).get("pageId")
        if not isinstance(page_id, str) or not page_id:
            raise EokaError(ErrorClass.PROTOCOL, "browser.new_page returned no pageId", code=Code.DECODE_FAILED)
        page = Page._create(self._session, page_id)
        if url is None:
            return page
        try:
            await page.goto(url, referrer=referrer, headers=headers, expect=expect, timeout=timeout)
        except BaseException as error:
            try:
                await asyncio.shield(page.close(timeout=CLOSE_GRACE))
            except EokaError as cleanup:
                raise BaseExceptionGroup("the navigation failed and closing its new tab failed too", [error, cleanup]) from error
            raise
        return page

    async def _close_late_tab(self, creation: asyncio.Task[Any]) -> None:
        try:
            result = await asyncio.wait_for(creation, CLOSE_GRACE)
        except TimeoutError:
            self._session.cleanup_errors.append(
                coded(
                    Code.CLEANUP_UNCERTAIN,
                    "an abandoned new_page did not return its tab in time; a connected browser may keep the tab",
                    request_state=RequestState.ACKNOWLEDGED,
                )
            )
            return
        except EokaError as error:
            if error.request_state not in {RequestState.ACKNOWLEDGED, RequestState.NOT_SENT}:
                self._session.cleanup_errors.append(
                    coded(Code.CLEANUP_UNCERTAIN, f"an abandoned new_page may have left a tab open: {error.message}", request_state=RequestState.ACKNOWLEDGED)
                )
            return
        try:
            await Page._create(self._session, result["pageId"]).close(timeout=CLOSE_GRACE)
        except EokaError as error:
            self._session.cleanup_errors.append(
                coded(
                    Code.CLEANUP_FAILED,
                    f"closing a tab created after its new_page was abandoned failed: {error.message}",
                    request_state=RequestState.ACKNOWLEDGED,
                )
            )

    def page(self, page_id: str) -> Page:
        """A handle on an existing tab by ID, such as one from ``tabs``. Nothing is sent until you use it."""
        return Page._create(self._session, page_id)

    async def tabs(self, *, timeout: float | None = None) -> list[TabInfo]:
        """The open tabs."""
        result = await self._session.call("browser.tabs", {}, timeout=_local(timeout))
        return [decode(TabInfo, tab) for tab in result["tabs"]]

    async def pages(self, *, timeout: float | None = None) -> list[Page]:
        """A ``Page`` for every open tab."""
        return [self.page(tab.id) for tab in await self.tabs(timeout=timeout)]

    async def close_tab(self, page_id: str, *, timeout: float | None = None) -> None:
        """Closes a tab by ID; ``Page.close`` does the same for a handle."""
        await self.page(page_id).close(timeout=timeout)

    def recording(self, recording_id: str) -> Recording:
        """A handle on a recording by ID, to read, stop or cancel it."""
        return Recording._create(self._session, recording_id)

    async def operation(self, operation_id: str, *, timeout: float | None = None) -> OperationRecord:
        """The current record of an operation, to recover an action after a lost reply."""
        return await self._session.operation_call("durableActions", "operations.get", {"id": operation_id}, timeout=_local(timeout))

    async def wait_operation(self, operation_id: str, *, timeout: float | None = None) -> OperationRecord:
        """Waits until an operation is no longer running and returns its record.

        ``timeout`` is how long the server waits, in seconds (default 30, at most a day);
        a record that is still running comes back with ``state`` ``RUNNING``.
        """
        budget = DEFAULT_WAIT_TIMEOUT if timeout is None else seconds(timeout, "timeout", maximum=MAX_WAIT)
        return await self._session.operation_call(
            "durableActions", "operations.wait", {"id": operation_id, "timeout_ms": millis(budget)}, timeout=budget + SERVER_GRACE
        )

    async def cancel_operation(self, operation_id: str, *, timeout: float | None = None) -> OperationRecord:
        """Asks the server to stop a running operation and returns its record, which may still be running."""
        return await self._session.operation_call("operationCancellation", "operations.cancel", {"id": operation_id}, timeout=_local(timeout))

    async def operations(self, *, limit: int | None = None, before: datetime | None = None, timeout: float | None = None) -> list[OperationRecord]:
        """The operations the server remembers, newest first.

        ``limit`` caps the list; ``before`` lists only operations started earlier, so pass
        the last record's ``started_at`` to page back.
        """
        params: dict[str, Any] = {}
        if limit is not None:
            if isinstance(limit, bool) or not isinstance(limit, int) or limit < 1:
                raise invalid(f"limit must be a positive int, got {limit!r}")
            params["limit"] = limit
        if before is not None:
            if not isinstance(before, datetime):
                raise invalid(f"before must be a datetime, got {type(before).__name__}")
            params["before_ms"] = math.floor(before.timestamp() * 1000)
        self._session.require_capability("durableActions")
        result = await self._session.call("operations.list", params, timeout=_local(timeout))
        return [decode(OperationRecord, record) for record in result]

    async def close(self) -> None:
        """Ends the session: stops eoka-server, and Chrome too when eoka launched it.

        Shutdown has a 45 s grace, after which eoka-server and its process group are
        killed. It runs to completion even if this call is cancelled, and every call shares
        it, so a later ``close`` waits for the same shutdown and reports its result. A
        failed shutdown raises ``Code.CLEANUP_FAILED`` or ``Code.CLEANUP_UNCERTAIN``.
        """
        if self._closing is None:
            self._closing = asyncio.get_running_loop().create_task(self._shutdown())
        await asyncio.shield(self._closing)

    async def _shutdown(self) -> None:
        errors: list[EokaError] = []
        loop = asyncio.get_running_loop()
        deadline = loop.time() + CLOSE_GRACE
        if self._session.cleanups:
            await asyncio.wait(set(self._session.cleanups), timeout=max(0.0, deadline - loop.time()))
        if self._session.transport.closed is None:
            try:
                await self._session.call("server.shutdown", {}, timeout=max(0.001, deadline - loop.time()))
            except EokaError as error:
                if error.code not in (Code.SESSION_CLOSED, Code.DEADLINE_EXCEEDED):
                    errors.append(error)
        self._session.transport.shutdown()
        try:
            code = await asyncio.wait_for(self._process.wait(), max(0.001, deadline - loop.time()))
        except TimeoutError:
            self._process.kill_tree()
            await self._process.wait()
            errors.append(
                coded(
                    Code.CLEANUP_UNCERTAIN, f"graceful shutdown exceeded {CLOSE_GRACE:g}s, so eoka-server was killed", request_state=RequestState.ACKNOWLEDGED
                )
            )
        else:
            if code != 0 and not errors:
                errors.append(
                    coded(
                        Code.CLEANUP_FAILED,
                        f"eoka-server exited with status {code}: {self._process.describe_stderr()[-2000:]}",
                        request_state=RequestState.ACKNOWLEDGED,
                    )
                )
        errors.extend(self._session.cleanup_errors)
        if len(errors) == 1:
            raise errors[0]
        if errors:
            raise BaseExceptionGroup("closing the browser failed", errors)


def _local(timeout: float | None) -> float | None:
    return None if timeout is None else seconds(timeout, "timeout")


class BrowserStart:
    """A browser that is starting: ``await`` it for the ``Browser``, or use it with ``async with``."""

    _method: str
    _params: dict[str, Any]
    _server_path: str | os.PathLike[str] | None
    _auto_download: bool
    _default_timeout: float | None
    _browser: Browser | None
    _started: bool

    def __init__(self, *args: object, **kwargs: object) -> None:
        """Not for applications: ``eoka.launch`` and ``eoka.connect`` return one."""
        raise TypeError("use eoka.launch() or eoka.connect()")

    @classmethod
    def _create(
        cls, method: str, params: dict[str, Any], server_path: str | os.PathLike[str] | None, auto_download: bool, default_timeout: float | None
    ) -> BrowserStart:
        start = cls.__new__(cls)
        start._method = method
        start._params = params
        start._server_path = server_path
        start._auto_download = auto_download
        start._default_timeout = default_timeout
        start._browser = None
        start._started = False
        return start

    def __await__(self) -> Generator[Any, None, Browser]:
        """Starts the browser and returns it."""
        return self._start().__await__()

    async def __aenter__(self) -> Browser:
        """Starts the browser; leaving the block closes it."""
        self._browser = await self._start()
        return self._browser

    async def __aexit__(self, kind: type[BaseException] | None, error: BaseException | None, traceback: TracebackType | None) -> None:
        """Closes the browser."""
        if self._browser is not None:
            await self._browser.close()

    async def _start(self) -> Browser:
        if self._started:
            raise invalid("this launch or connect was already started; call eoka.launch() or eoka.connect() again for another browser")
        self._started = True
        path, source = await asyncio.to_thread(resolve_server, self._server_path, self._auto_download)
        process = await spawn(path)
        stdout, stdin = process.process.stdout, process.process.stdin
        if stdout is None or stdin is None:
            raise coded(Code.LAUNCH_FAILED, f"{path} started without stdio pipes")
        transport = Transport(stdout, stdin, default_timeout=self._default_timeout)
        transport.start()
        session = Session(transport)
        try:
            info = await self._hello(transport, path, source)
            if "autoSolveCloudflare" in self._params:
                transport.require_capability("cloudflareAutoSolve")
            result = await transport.call(self._method, self._params)
            session_info = decode(BrowserSessionInfo, result)
            if not session_info.browser_version.strip() or (self._method == "browser.connect" and session_info.ownership != BrowserOwnership.BORROWED):
                raise coded(Code.PROTOCOL_MISMATCH, "eoka-server returned invalid browser ownership or version", request_state=RequestState.ACKNOWLEDGED)
        except BaseException as error:
            placeholder = ServerInfo(ProtocolVersion(PROTOCOL["major"], PROTOCOL["minor"]), "", "", (), (), TransportLimits(MAX_MESSAGE_BYTES, MAX_IN_FLIGHT))
            browser = Browser._create(session, process, placeholder, BrowserSessionInfo(BrowserOwnership.BORROWED, ""))
            try:
                await asyncio.shield(browser.close())
            except (EokaError, BaseExceptionGroup) as cleanup:
                _with_stderr(error, process)
                if isinstance(cleanup, EokaError) and cleanup.code == Code.CLEANUP_UNCERTAIN:
                    raise BaseExceptionGroup("starting the browser failed and its cleanup is uncertain", [error, cleanup]) from error
            _with_stderr(error, process)
            raise
        return Browser._create(session, process, info, session_info)

    async def _hello(self, transport: Transport, path: str, source: Source) -> ServerInfo:
        try:
            raw = await transport.call("server.hello", {"protocol": PROTOCOL})
        except EokaError as error:
            if error.error_class in (ErrorClass.UNKNOWN_METHOD, ErrorClass.PROTOCOL_MISMATCH):
                raise coded(
                    Code.PROTOCOL_MISMATCH,
                    f"{path} does not speak sidecar protocol 4.0 ({error.message}); pass a compatible server_path or EOKA_SERVER_BIN",
                    request_state=RequestState.ACKNOWLEDGED,
                    data=error.data,
                ) from error
            raise
        try:
            info = decode(ServerInfo, raw)
        except EokaError as error:
            raise coded(Code.PROTOCOL_MISMATCH, f"invalid server.hello reply: {error.message}", request_state=RequestState.ACKNOWLEDGED) from error
        if info.protocol.major != PROTOCOL["major"]:
            raise coded(
                Code.PROTOCOL_MISMATCH,
                f"server protocol {info.protocol.major}.{info.protocol.minor} is incompatible with client protocol 4.0",
                request_state=RequestState.ACKNOWLEDGED,
            )
        if not info.server_version or not info.core_version or info.limits.max_message_bytes <= 0 or info.limits.max_in_flight <= 0:
            raise coded(Code.PROTOCOL_MISMATCH, "server.hello omitted versions or positive transport limits", request_state=RequestState.ACKNOWLEDGED)
        for method in ("server.hello", "server.shutdown", self._method):
            if method not in info.methods:
                raise coded(Code.PROTOCOL_MISMATCH, f"eoka-server does not advertise the required method {method}", request_state=RequestState.ACKNOWLEDGED)
        if "gracefulShutdown" not in info.capabilities:
            raise coded(
                Code.PROTOCOL_MISMATCH, "eoka-server does not advertise the required gracefulShutdown capability", request_state=RequestState.ACKNOWLEDGED
            )
        if source != Source.CONFIGURED and info.server_version != __version__:
            remedy = (
                "delete it so the next launch downloads it again"
                if source == Source.DOWNLOADED
                else "install the matching release on PATH, or pass server_path or EOKA_SERVER_BIN"
            )
            raise coded(
                Code.PROTOCOL_MISMATCH,
                f"the eoka-server at {path} reports version {info.server_version}, not the pinned {__version__}; {remedy}",
                request_state=RequestState.ACKNOWLEDGED,
            )
        transport.methods = frozenset(info.methods)
        transport.capabilities = frozenset(info.capabilities)
        transport.message_limit = min(MAX_MESSAGE_BYTES, info.limits.max_message_bytes)
        transport.in_flight_limit = min(MAX_IN_FLIGHT, info.limits.max_in_flight)
        return info


def _with_stderr(error: BaseException, process: ServerProcess) -> None:
    if isinstance(error, EokaError) and error.code in (Code.LAUNCH_FAILED, Code.SESSION_CLOSED, Code.PROTOCOL_MISMATCH):
        tail = process.describe_stderr()
        if tail and "eoka-server stderr" not in error.message:
            error.message = f"{error.message}\neoka-server stderr:\n{tail[-4000:]}"
            error.args = (error._render(),)


def launch(
    *,
    headless: bool = True,
    executable_path: str | os.PathLike[str] | None = None,
    user_data_dir: str | os.PathLike[str] | None = None,
    runtime_dir: str | os.PathLike[str] | None = None,
    sandbox: bool = True,
    proxy: str | None = None,
    user_agent: str | None = None,
    timezone: str | None = None,
    viewport: tuple[int, int] | None = None,
    device_scale_factor: float | None = None,
    extra_args: Sequence[str] = (),
    auto_solve_cloudflare: bool | AutoSolveCloudflare = False,
    server_path: str | os.PathLike[str] | None = None,
    auto_download: bool = True,
    default_timeout: float | None = DEFAULT_CALL_TIMEOUT,
) -> BrowserStart:
    """Starts eoka-server and a new Chrome; ``await`` the result or use it with ``async with``.

    ``executable_path`` picks Chrome (default ``EOKA_CHROME_PATH``, else eoka-server finds
    an installed Chrome). ``user_data_dir`` keeps a durable, caller-owned profile and
    ``runtime_dir`` holds temporary files; paths must be absolute. ``sandbox=False`` only
    where the container cannot provide one. ``proxy`` is ``socks5://`` or ``http://``,
    credentials included; they never appear in errors. ``viewport`` is ``(width, height)``
    in CSS pixels. eoka-server comes from ``server_path``, ``EOKA_SERVER_BIN``, ``PATH``
    (version-checked), or a SHA-256-verified download of the pinned release unless
    ``auto_download=False``. ``default_timeout`` bounds calls that take no ``timeout``, in
    seconds (None turns it off). Invalid options raise ``Code.INVALID_PARAMS`` before
    anything starts.
    """
    for flag, value in (("headless", headless), ("sandbox", sandbox)):
        if not isinstance(value, bool):
            raise invalid(f"{flag} must be True or False, got {value!r}")
    params: dict[str, Any] = {"headless": headless, "sandbox": sandbox}
    chrome = executable_path if executable_path is not None else os.environ.get("EOKA_CHROME_PATH") or None
    fields = {
        "executablePath": _absolute(chrome, "executable_path"),
        "userDataDir": _absolute(user_data_dir, "user_data_dir"),
        "runtimeDir": _absolute(runtime_dir, "runtime_dir"),
        "proxy": None if proxy is None else _proxy(proxy),
        "userAgent": user_agent,
        "timezone": timezone,
        "autoSolveCloudflare": _cloudflare(auto_solve_cloudflare),
    }
    params.update({key: value for key, value in fields.items() if value is not None})
    if viewport is not None:
        params["viewportWidth"], params["viewportHeight"] = _viewport(viewport)
    if device_scale_factor is not None:
        params["deviceScaleFactor"] = scale_factor(device_scale_factor)
    if isinstance(extra_args, str) or not all(isinstance(arg, str) for arg in extra_args):
        raise invalid("extra_args is a sequence of Chrome switches such as ['--lang=fr']")
    if extra_args:
        params["extraArgs"] = list(extra_args)
    return BrowserStart._create("browser.launch", params, server_path, auto_download, _default(default_timeout))


def connect(
    ws_endpoint: str,
    *,
    auto_solve_cloudflare: bool | AutoSolveCloudflare = False,
    server_path: str | os.PathLike[str] | None = None,
    auto_download: bool = True,
    default_timeout: float | None = DEFAULT_CALL_TIMEOUT,
) -> BrowserStart:
    """Starts eoka-server attached to a running Chrome; ``await`` the result or use it with ``async with``.

    ``ws_endpoint`` is the browser's ``ws://host:port/devtools/browser/<id>`` DevTools
    endpoint. ``close`` disconnects and leaves that Chrome and its tabs running; existing
    tabs are reachable through ``tabs`` and ``page``.
    """
    _connect_endpoint(ws_endpoint)
    params: dict[str, Any] = {"wsEndpoint": ws_endpoint}
    cloudflare = _cloudflare(auto_solve_cloudflare)
    if cloudflare is not None:
        params["autoSolveCloudflare"] = cloudflare
    return BrowserStart._create("browser.connect", params, server_path, auto_download, _default(default_timeout))


def _default(value: float | None) -> float | None:
    return None if value is None else seconds(value, "default_timeout")
