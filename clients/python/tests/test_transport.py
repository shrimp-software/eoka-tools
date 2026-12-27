from __future__ import annotations

import asyncio
import json
import random
from collections.abc import AsyncIterator
from contextlib import asynccontextmanager
from typing import Any

import pytest

from eoka import EokaError, ErrorClass, RequestState
from eoka._transport import Transport


class Server:
    def __init__(self) -> None:
        self.reader = asyncio.StreamReader()
        self.unanswered: list[int] = []
        self.peak = 0
        self.served = 0
        self.answering = False

    def write(self, data: bytes) -> None:
        self.unanswered.append(json.loads(data)["id"])
        self.peak = max(self.peak, len(self.unanswered))
        if self.answering:
            asyncio.get_running_loop().call_soon(self.answer)

    async def drain(self) -> None:
        return None

    def close(self) -> None:
        self.reader.feed_eof()

    def answer(self) -> None:
        if self.unanswered:
            self.served += 1
            self.reader.feed_data(json.dumps({"id": self.unanswered.pop(0), "result": None}).encode() + b"\n")

    def answer_from_now_on(self) -> None:
        self.answering = True
        for _ in range(len(self.unanswered)):
            self.answer()


@asynccontextmanager
async def session(limit: int) -> AsyncIterator[tuple[Transport, Server]]:
    server = Server()
    transport = Transport(server.reader, server, in_flight_limit=limit)
    transport.start()
    try:
        yield transport, server
    finally:
        transport.shutdown()
        assert transport._reader_task is not None
        await transport._reader_task


async def settle() -> None:
    for _ in range(20):
        await asyncio.sleep(0)


def queued(transport: Transport, count: int, **options: Any) -> list[asyncio.Task[Any]]:
    return [asyncio.create_task(transport.call("info", **options)) for _ in range(count)]


async def test_queued_calls_wake_once_each_and_run_in_order(monkeypatch: pytest.MonkeyPatch) -> None:
    calls = 1000
    async with session(8) as (transport, server):
        loop = asyncio.get_running_loop()
        create, created = loop.create_future, 0

        def counted() -> asyncio.Future[Any]:
            nonlocal created
            created += 1
            return create()

        monkeypatch.setattr(loop, "create_future", counted)
        finished: list[asyncio.Task[Any]] = []
        tasks = queued(transport, calls)
        for task in tasks:
            task.add_done_callback(finished.append)
        await settle()
        assert len(server.unanswered) == 8
        server.answer_from_now_on()
        await asyncio.gather(*tasks)
        assert finished == tasks
        assert server.peak == 8
        assert created < calls * 10


async def test_a_caller_cancelled_as_its_turn_comes_passes_the_turn_on() -> None:
    async with session(1) as (transport, server):
        first, woken, last = queued(transport, 3)
        await settle()
        transport._handle(b'{"id":1,"result":null}')
        server.unanswered.clear()
        assert transport._waiting[0].done()
        woken.cancel()
        await settle()
        assert woken.cancelled()
        assert server.unanswered == [2]
        server.answer()
        await asyncio.gather(first, last)


async def test_a_slot_freed_while_the_next_caller_is_being_cancelled_is_not_lost() -> None:
    async with session(1) as (transport, server):
        first, cancelled, last = queued(transport, 3)
        await settle()
        cancelled.cancel()
        assert transport._waiting[0].cancelled()
        server.answer_from_now_on()
        await asyncio.gather(first, last)
        assert cancelled.cancelled()


async def test_deadlines_that_expire_in_the_queue_leave_the_other_callers_waiting() -> None:
    async with session(1) as (transport, server):
        patient = queued(transport, 1)
        await settle()
        hurried = queued(transport, 50, timeout=0.02)
        patient += queued(transport, 5)
        for result in await asyncio.gather(*hurried, return_exceptions=True):
            assert isinstance(result, EokaError)
            assert result.error_class == ErrorClass.DEADLINE_EXCEEDED
            assert result.request_state == RequestState.NOT_SENT
        assert len(transport._waiting) == 5
        server.answer_from_now_on()
        await asyncio.gather(*patient)
        assert server.served == 6


async def test_closing_the_connection_ends_every_queued_call() -> None:
    async with session(2) as (transport, server):
        tasks = queued(transport, 200)
        await settle()
        server.close()
        results = await asyncio.gather(*tasks, return_exceptions=True)
        states = [result.request_state for result in results if isinstance(result, EokaError)]
        assert states == [RequestState.MAY_HAVE_BEEN_SENT] * 2 + [RequestState.NOT_SENT] * 198
        assert not transport._waiting


@pytest.mark.parametrize("seed", range(20))
async def test_no_turn_is_lost_under_random_cancellation_and_deadlines(seed: int) -> None:
    chance = random.Random(seed)
    async with session(chance.choice([1, 2, 7])) as (transport, server):
        server.answering = True
        kept: list[asyncio.Task[Any]] = []
        dropped: list[asyncio.Task[Any]] = []
        for _ in range(300):
            kind = chance.random()
            if kind < 0.4:
                kept += queued(transport, 1)
            elif kind < 0.7:
                dropped += queued(transport, 1, timeout=chance.random() / 200)
            else:
                dropped += queued(transport, 1)
            if dropped and chance.random() < 0.5:
                chance.choice(dropped).cancel()
            if chance.random() < 0.3:
                await asyncio.sleep(0)
        async with asyncio.timeout(10):
            await asyncio.gather(*kept)
            await asyncio.gather(*dropped, return_exceptions=True)
        await settle()
        assert not transport._waiting
        assert not transport._pending
        assert not transport._abandoned
