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


def from_parameter(connection, socket, asyncio):
    try:
        connection.recv(10)
    except socket.timeout:
        raise asyncio.TimeoutError


def from_local(connection):
    socket = connection.module
    try:
        connection.recv(10)
    except socket.timeout:
        return None


def other_module(connection):
    from project.errors import timeout
    from project import asyncio

    try:
        connection.recv(10)
    except timeout:
        raise asyncio.TimeoutError("slow")


def handed_on():
    raise ValueError(socket.timeout)


def own_class(connection):
    class TimeoutError(Exception):
        pass

    try:
        connection.recv(10)
    except socket.timeout:
        raise TimeoutError


from project.errors import timeout as Slow


def slow():
    raise Slow


def unrelated_import():
    from socket import timeout as Slow

    return Slow
