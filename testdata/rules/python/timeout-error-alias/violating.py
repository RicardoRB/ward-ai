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


def raise_late():
    raise socket.timeout


def renamed(connection):
    import asyncio as aio
    import socket as net
    from asyncio import exceptions
    from asyncio.exceptions import TimeoutError as AsyncTimeout
    from socket import timeout

    try:
        connection.recv(10)
    except net.timeout:
        pass
    except aio.TimeoutError:
        pass
    except exceptions.TimeoutError:
        pass
    except AsyncTimeout as error:
        raise timeout("slow") from error
    except asyncio.exceptions.TimeoutError:
        pass
    except (asyncio.TimeoutError, socket.timeout):
        pass
    except (TimeoutError, asyncio.TimeoutError):
        pass


def dropped_import(task):
    from asyncio import TimeoutError

    try:
        task.result()
    except TimeoutError:
        pass
# The fixture run does not apply the version filter: a project whose oldest Python is below 3.10
# gets none of these, and below 3.11 only those of the socket module.


from socket import timeout as Expired


def expire():
    raise Expired


def unrelated():
    from project.errors import timeout as Expired

    return Expired
