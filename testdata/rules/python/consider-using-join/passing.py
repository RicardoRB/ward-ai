words = ['a', 'b']
parts = ''
for w in words:
    parts += w
    print(parts)
num = 0
for w in words:
    num += 1


async def gather(stream):
    text = ""
    async for chunk in stream:
        text += chunk
    return text
