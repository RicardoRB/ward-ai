import asyncio
import socket


def read(connection):
    try:
        return connection.recv(10)
    except TimeoutError:
        return None
    except socket.error:
        raise TimeoutError("slow")


async def wait(task):
    try:
        await asyncio.wait_for(task, 1)
    except asyncio.CancelledError:
        raise


note = "except socket.timeout:"
# except socket.timeout:
