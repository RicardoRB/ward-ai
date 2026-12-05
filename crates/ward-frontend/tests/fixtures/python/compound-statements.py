@decorator
@pkg.other(1, key=2)
class Child(Base, metaclass=Meta, flag=True):
    """Doc."""
    attr = 1

    @property
    def value(self):
        return self._value

    async def load(self, *args, key=None, **kwargs):
        async with lock as held, other:
            async for item in stream():
                await item
        return await self.fetch()


def generator(first, /, second, *, third=3, **rest):
    yield first
    yield from second
    value = yield
    return


for i, j in pairs:
    if i:
        continue
    elif j:
        break
    else:
        pass
else:
    done = True

while running:
    step()
else:
    finish()

try:
    risky()
except (KeyError, ValueError) as error:
    handle(error)
except OSError:
    pass
except:
    raise
else:
    ok()
finally:
    close()

with open(path) as handle, closing(thing):
    handle.read()

if a: b = 1
while c: d()
class Empty: pass
