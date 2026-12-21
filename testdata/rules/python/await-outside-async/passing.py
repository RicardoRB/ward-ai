async def g():
    await h()


def names_that_start_with_await(call, awaitable, awaiting):
    if call.await_args is None:
        return awaitable
    await_args = awaiting
    return f"{await_args}{call.await_count}"


async def nested():
    def inner(awaitable_value):
        return awaitable_value

    return await inner(1)
