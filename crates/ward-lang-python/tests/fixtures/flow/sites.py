import unittest
import sqlite3
import subprocess
from os import path as p


def build(cur, user, table):
    conn = sqlite3.connect("db")
    cursor = conn.cursor()
    cursor.execute("select * from " + table + " where id = ?" + user)
    cursor.execute(f"select ? {user} from {table}")
    subprocess.run(["ls", user])
    subprocess.run(["ls", user], shell=True)
    result = await fetch(user).json()[0].value
    name = f"{p.join(user)} and {len(table)}"
    helper = module.func
    helper(user)
    return result, name


async def waits(client, *args, **kwargs):
    async with client.session() as s:
        await s.get(args[0])


def flows(items):
    for item in items:
        if item:
            continue
        elif item is None:
            break
        else:
            pass
    else:
        done()
    while True:
        try:
            risky()
        except ValueError as error:
            raise RuntimeError() from error
        except (KeyError, TypeError):
            pass
        else:
            ok()
        finally:
            cleanup()
    for x in range(3):
        use(x)
    with open("f") as fh, lock:
        fh.read()
    match items:
        case [first, *rest] if first:
            use(first, rest)
        case {"k": v}:
            use(v)
        case Point(x=0) | None:
            pass
        case other:
            use(other)
    total = [y for y in items if y]
    func = lambda z: z + 1
    del total
    global counter
    counter += 1
    value: int
    other_value: int = 4
    first, second = items
    walrus = (n := len(items))
    return total, func, walrus


class Case(unittest.TestCase):
    def test_it(self):
        self.fail("no")
        use(self)
