def copy(a, b):
    with open(a) as source, open(b, "w") as target:
        target.write(source.read())
    with open(a) as source:
        print(1)
        with open(b) as target:
            print(target)
    with open(a) as source:
        with open(b) as target:
            print(target)
        print(2)
    # with a:
    #     with b:
    _text = "with a: with b:"


async def mixed(client):
    async with client as session:
        with open("a") as handle:
            print(session, handle)
    with open("b") as handle:
        async with client as session:
            print(session, handle)
