import multiprocessing
import queue
import threading
from queue import Queue as ThreadQueue

jobs = queue.Queue()


async def annotated(q: queue.Queue):
    item = q.get(timeout=0.1)
    q.put(item)
    q.join()


async def from_import(q: ThreadQueue[int]):
    return q.get()


async def local_constructor():
    inbox = queue.PriorityQueue()
    inbox.get()


async def module_queue():
    jobs.get()


async def process_queue(q: multiprocessing.Queue):
    q.get()


async def primitives(lock: threading.Lock, done: threading.Event, gate: threading.Semaphore):
    lock.acquire()
    done.wait()
    gate.acquire(timeout=1)


async def blocking_flag_kept(q: queue.Queue):
    q.get(block=True)
    q.put(1, True)


class Worker:
    def __init__(self):
        self.inbox = queue.Queue()
        self.ready = threading.Event()

    async def run(self):
        self.inbox.get()
        self.ready.wait()


async def simple_queue_get(q: queue.SimpleQueue):
    q.get()


async def process_simple_queue_put(q: multiprocessing.SimpleQueue):
    q.put(1)
