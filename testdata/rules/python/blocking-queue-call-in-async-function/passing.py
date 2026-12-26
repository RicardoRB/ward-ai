import asyncio
import queue
import threading
from asyncio import Queue as AsyncQueue

jobs = asyncio.Queue()


async def asyncio_queue(q: asyncio.Queue):
    item = await q.get()
    await q.put(item)
    await q.join()


async def asyncio_queue_alias(q: AsyncQueue):
    return await q.get()


async def asyncio_local():
    inbox = asyncio.Queue()
    return await inbox.get()


async def module_asyncio_queue():
    return await jobs.get()


async def does_not_block(q: queue.Queue, lock: threading.Lock):
    q.get(block=False)
    q.get(False)
    q.put(1, block=False)
    q.put(1, False)
    q.get_nowait()
    q.put_nowait(1)
    lock.acquire(blocking=False)
    lock.acquire(False)


async def unknown_receivers(q, items, mapping):
    q.get()
    items.get()
    mapping.get("key")
    other.queue.get()


async def rebound(q: queue.Queue):
    q = asyncio.Queue()
    await q.get()


async def shadowed_by_parameter(jobs):
    jobs.get()


async def shadowed_by_asyncio_assignment():
    box = queue.Queue()
    box = asyncio.Queue()
    await box.get()


def synchronous(q: queue.Queue):
    q.get()


async def nested_sync_function(q: queue.Queue):
    def drain():
        return q.get()

    return await asyncio.to_thread(drain)


async def lambda_in_coroutine(q: queue.Queue):
    loop = asyncio.get_running_loop()
    return await loop.run_in_executor(None, lambda: q.get())


async def handed_to_a_thread(q: queue.Queue):
    return await asyncio.to_thread(q.get)


async def a_string_and_a_comment():
    text = "q.get()"
    # q.get(timeout=1)
    return text


class Worker:
    def __init__(self):
        self.inbox = asyncio.Queue()

    async def run(self):
        return await self.inbox.get()


class Mixed:
    def __init__(self, kind):
        self.inbox = queue.Queue()
        if kind:
            self.inbox = asyncio.Queue()

    async def run(self):
        self.inbox.get()


async def simple_queue_put(q: queue.SimpleQueue):
    q.put(1)
    q.put(2, block=True, timeout=5)


class Relay:
    def __init__(self):
        self.outbox: queue.SimpleQueue[int] | None = None
        self.inbox = queue.SimpleQueue()

    async def run(self):
        self.outbox.put(1)
        self.inbox.put(1)
        self.inbox.get_nowait()
