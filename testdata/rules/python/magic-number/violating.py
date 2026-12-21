def big(size, other):
    return size > 10 or other == 40 and size < 1000


def pause(client, items):
    client.create(budget_tokens=4000)
    wait(30)
    ranks = {"first": 8, 200: "ok"}
    total = items * 60 + 3.5
    total += 9
    items.append(-5)
    return total, ranks, Timeout(5.0, pool=60.0)


class Worker:
    def run(self):
        retries = foo(5)
        return retries
