from __future__ import annotations

import asyncio
import re
import uuid
from typing import Any

from ._codes import Code, ErrorClass
from ._errors import EokaError, OperationError, RequestState, coded
from ._records import OperationRecord, decode
from ._transport import Transport

ABANDONED_CANCEL_TIMEOUT = 2.0


def new_operation_id() -> str:
    """A fresh operation ID (a UUID), to pass as ``operation_id`` so you hold it before anything is sent."""
    return str(uuid.uuid4())


UUID_PATTERN = re.compile(r"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$", re.IGNORECASE)


def checked_operation_id(value: str | None) -> str:
    if value is None:
        return new_operation_id()
    if not isinstance(value, str) or not UUID_PATTERN.match(value):
        raise unsent_operation(Code.INVALID_PARAMS, f"operation_id must be a UUID such as eoka.new_operation_id() returns, got {value!r}", str(value))
    return value


class Session:
    def __init__(self, transport: Transport) -> None:
        self.transport = transport
        self.cleanups: set[asyncio.Task[Any]] = set()
        self.cleanup_errors: list[EokaError] = []

    async def call(self, method: str, params: Any = None, *, timeout: float | None = None) -> Any:
        return await self.transport.call(method, params, timeout=timeout)

    def require_capability(self, capability: str) -> None:
        self.transport.require_capability(capability)

    def has_capability(self, capability: str) -> bool:
        return capability in self.transport.capabilities

    def supports(self, method: str) -> bool:
        return self.transport.supports(method)

    async def operation_call(self, capability: str, method: str, params: dict[str, Any], *, timeout: float | None = None) -> OperationRecord:
        self.require_capability(capability)
        return decode(OperationRecord, await self.call(method, params, timeout=timeout))

    def track(self, task: asyncio.Task[Any]) -> None:
        self.cleanups.add(task)
        task.add_done_callback(self.cleanups.discard)

    def cancel_abandoned(self, operation_id: str) -> None:
        if not self.has_capability("operationCancellation") or self.transport.closed is not None:
            return

        async def cancel() -> None:
            try:
                await self.call("operations.cancel", {"id": operation_id}, timeout=ABANDONED_CANCEL_TIMEOUT)
            except EokaError:
                pass

        self.track(asyncio.get_running_loop().create_task(cancel()))


def operation_failure(error: BaseException, operation_id: str, record: OperationRecord | None = None) -> OperationError:
    if isinstance(error, OperationError) and error.operation_id == operation_id:
        return error
    if isinstance(error, EokaError):
        failure = OperationError(
            error.error_class,
            error.message,
            operation_id=operation_id,
            record=record,
            code=error.code,
            data=error.data,
            request_state=error.request_state,
        )
    else:
        failure = OperationError(ErrorClass.OPERATION, str(error), operation_id=operation_id, record=record, request_state=RequestState.MAY_HAVE_BEEN_SENT)
    failure.__cause__ = error
    return failure


def unsent_operation(code: Code, message: str, operation_id: str) -> OperationError:
    base = coded(code, message)
    return OperationError(base.error_class, message, operation_id=operation_id, code=code, request_state=RequestState.NOT_SENT)
