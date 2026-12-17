import asyncio
import socket


def read(connection):
    try:
        return connection.recv(10)
    except socket.timeout:
        return None


async def wait(task):
    try:
        await asyncio.wait_for(task, 1)
    except asyncio.TimeoutError:
        raise asyncio.TimeoutError("slow")


def retry(connection):
    try:
        connection.recv(10)
    except (OSError, socket.timeout):
        pass
