import asyncio


def synchronous():
    return asyncio.get_event_loop()


async def running():
    return asyncio.get_running_loop()


async def nested_sync_function():
    def build():
        return asyncio.get_event_loop()

    return build


async def a_string_and_a_comment():
    # asyncio.get_event_loop() is the old spelling
    return "asyncio.get_event_loop()"


def get_event_loop():
    return None


async def local_function_of_the_same_name():
    return get_event_loop()
