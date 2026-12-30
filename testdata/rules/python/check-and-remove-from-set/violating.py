import typing as t
from collections.abc import MutableSet
from typing import Optional, Set

pending = {"first"}
if "first" in pending:
    pending.remove("first")


def forget(seen: set, item):
    if item in seen:
        seen.remove(item)


def forget_typed(seen: set[str], other: Set[int], shared: MutableSet, item):
    if item in seen: seen.remove(item)
    if item in other:
        other.remove(item)
    if item in shared:
        shared.remove(item)


def forget_optional(later: set[str] | None, last: Optional[t.Set[str]], item):
    if item in later:
        later.remove(item)
    if item in last:
        last.remove(item)


def forget_local(items, item):
    seen = set()
    seen |= set(items)
    unique = {entry for entry in items}
    copy = unique
    if item in seen:
        seen.remove(item)
    if item in copy:
        copy.remove(item)
    if item in pending:
        pending.remove(item)


class Registry:
    names = None

    def __init__(self, open_names: set[str]):
        self.names = set()
        self.open_names = open_names

    def drop(self, name):
        if name in self.names:
            self.names.remove(name)
        if name in self.open_names:
            self.open_names.remove(name)


from typing import Set as Members


def forget_member(members: Members, item):
    if item in members:
        members.remove(item)


try:
    from typing import Set as Group
except ImportError:
    from typing_extensions import Set as Group


def forget_grouped(group: Group, item):
    if item in group:
        group.remove(item)


def unrelated():
    from other import Set as Members

    return Members
