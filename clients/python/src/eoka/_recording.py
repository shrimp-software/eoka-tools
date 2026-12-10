from __future__ import annotations

from typing import TYPE_CHECKING

from ._codes import Code, ErrorClass
from ._errors import EokaError, RequestState
from ._records import Artifact, RecordingRecord, RecordingState, decode
from ._timing import seconds

if TYPE_CHECKING:
    from ._session import Session


def _snake(name: str) -> str:
    return "".join(f"_{char.lower()}" if char.isupper() and index else char.lower() for index, char in enumerate(name))


def recording_failure(error: EokaError | None, recording_id: str, path: str | None, record: RecordingRecord | None = None) -> EokaError:
    data = {"recordingId": recording_id, "path": path, "recording": record}
    if record is not None and record.failure is not None:
        data["partialPath"] = record.failure.partial_path
        failure = EokaError(
            record.failure.code,
            f"recording {recording_id} failed at {record.failure.stage}: {record.failure.message}",
            code=_snake(str(record.failure.code)),
            data=data,
        )
    elif record is not None:
        failure = EokaError(ErrorClass.RECORDING_INVALID_STATE, f"recording {recording_id} is {record.state}", code=Code.RECORDING_INVALID_STATE, data=data)
    elif error is not None:
        failure = EokaError(error.error_class, error.message, code=error.code, data={**data, "server": error.data}, request_state=error.request_state)
    else:
        failure = EokaError(ErrorClass.RECORDING_FAILED, f"recording {recording_id} failed", code=Code.RECORDING_FAILED, data=data)
    failure.__cause__ = error
    return failure


class Recording:
    """A native page recording, addressed by ID. Get one from ``page.record`` or ``browser.recording``."""

    _session: Session
    _id: str
    _record: RecordingRecord | None

    def __init__(self, *args: object, **kwargs: object) -> None:
        """Not for applications: get a recording from ``page.record`` or ``browser.recording``."""
        raise TypeError("get a Recording from page.record() or browser.recording()")

    @classmethod
    def _create(cls, session: Session, recording_id: str, record: RecordingRecord | None = None) -> Recording:
        recording = cls.__new__(cls)
        recording._session = session
        recording._id = recording_id
        recording._record = record
        return recording

    @property
    def id(self) -> str:
        """The recording's ID, for ``browser.recording`` after a restart of your code."""
        return self._id

    @property
    def record(self) -> RecordingRecord | None:
        """The latest record this handle has seen."""
        return self._record

    def __repr__(self) -> str:
        """The recording's ID."""
        return f"Recording(id={self._id!r})"

    async def status(self, *, timeout: float | None = None) -> RecordingRecord:
        """Reads the recording's current record."""
        return await self._call("recording.get", timeout)

    async def stop(self, *, timeout: float | None = None) -> Artifact:
        """Stops the recording, waits for the MP4 to be published and returns it.

        A recording that failed raises an ``EokaError`` with the recording's class and code;
        its ``data`` holds the terminal record and any retained partial file.
        """
        record = await self._call("recording.stop", timeout)
        if record.state != RecordingState.COMPLETED or record.artifact is None:
            raise recording_failure(None, self._id, record.path, record)
        return record.artifact

    async def cancel(self, *, timeout: float | None = None) -> RecordingRecord:
        """Stops the recording without publishing it and returns its record."""
        return await self._call("recording.cancel", timeout)

    async def _call(self, method: str, timeout: float | None) -> RecordingRecord:
        self._session.require_capability("nativeRecording")
        local = None if timeout is None else seconds(timeout, "timeout")
        try:
            record = decode(RecordingRecord, await self._session.call(method, {"recordingId": self._id}, timeout=local))
        except EokaError as error:
            if error.request_state == RequestState.NOT_SENT:
                raise
            raise recording_failure(error, self._id, None if self._record is None else self._record.path) from error
        self._record = record
        return record
