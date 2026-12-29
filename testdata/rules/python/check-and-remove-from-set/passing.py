import zipfile
from collections import deque
from collections.abc import Set
from project.sets import OrderedSet

known = set()
ordered = ["first"]


def forget(seen, item, other):
    seen.discard(item)
    if item in seen:
        seen.remove(item)


def forget_shapes(seen: set, item, other):
    if item in seen:
        seen.remove(other)
    if item in seen:
        seen.remove(item)
        print(item)
    if item in seen:
        seen.remove(item)
    else:
        print(item)
    if item not in seen:
        seen.remove(item)
    # if item in seen: seen.remove(item)
    _text = "if item in seen: seen.remove(item)"


def forget_entry(path, name):
    names = zipfile.ZipFile(path).namelist()
    if name in names:
        names.remove(name)
    if name in ordered:
        ordered.remove(name)


def forget_other_collections(rows: list[str], table: dict, queue: deque, frozen: Set, custom: OrderedSet, item):
    if item in rows:
        rows.remove(item)
    if item in table:
        table.remove(item)
    if item in queue:
        queue.remove(item)
    if item in frozen:
        frozen.remove(item)
    if item in custom:
        custom.remove(item)


def shadows_module_name(known, item):
    if item in known:
        known.remove(item)


def rebinds(items, item):
    seen = set()
    seen = list(items)
    if item in seen:
        seen.remove(item)
    first, rest = set(), set()
    if item in first:
        first.remove(item)
    for group in items:
        if item in group:
            group.remove(item)


def rebinds_module_name():
    global ordered
    ordered = load()


def nested():
    known = []

    def drop(item):
        if item in known:
            known.remove(item)


def local_set_type(item):
    set = OrderedSet
    seen = set()
    if item in seen:
        seen.remove(item)


class Registry:
    def __init__(self):
        self.names = set()
        self.order = []

    def reset(self):
        self.names = []

    def drop(self, name):
        if name in self.names:
            self.names.remove(name)
        if name in self.order:
            self.order.remove(name)
        if name in self.inherited:
            self.inherited.remove(name)


from other import thing as Bag


def forget_from_bag(bag: Bag, item):
    if item in bag:
        bag.remove(item)


def unrelated_import():
    from typing import Set as Bag

    return Bag
