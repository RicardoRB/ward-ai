import trio


async def main():
    with trio.move_on_after(2):
        print("waiting")
