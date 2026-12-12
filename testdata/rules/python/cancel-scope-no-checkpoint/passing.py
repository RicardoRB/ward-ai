import trio


async def main():
    with trio.move_on_after(2):
        await trio.sleep(5)
    with open("a.txt") as handle:
        print(handle)


# with trio.move_on_after(2): print(1)
TEXT = "with trio.move_on_after(2): print(1)"
