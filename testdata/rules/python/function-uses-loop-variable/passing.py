for i in range(2):
    print(i)


def best_per_target(targets, items, score):
    for target in targets:
        best = max(items, key=lambda item: score(item, target))
        print(best)


def lowest_per_target(targets, items, score):
    for target in targets:
        print(min(items, key=lambda item: score(item, target)))


def ordered_per_index(rows, indexes):
    for index in indexes:
        print(sorted(rows, key=lambda row: row[index], reverse=True))


def sorted_in_place(rows, indexes):
    for index in indexes:
        rows.sort(key=lambda row: row[index])


def attribute_receiver_sorted_in_place(self, indexes):
    for index in indexes:
        self.rows.sort(key=lambda row: row[index])


def heap_functions(heapq, scores, count, limits):
    for limit in limits:
        print(heapq.nlargest(count, scores, key=lambda score: abs(score - limit)))
        print(heapq.nsmallest(count, scores, lambda score: abs(score - limit)))


def imported_heap_functions(scores, limits):
    import heapq as hq
    from heapq import nlargest

    for limit in limits:
        print(hq.nsmallest(2, scores, key=lambda score: abs(score - limit)))
        print(nlargest(2, scores, key=lambda score: abs(score - limit)))


async def awaited_call_around_a_key(targets, items, score, fetch):
    for target in targets:
        await fetch(sorted(items, key=lambda item: score(item, target)))
