import sqlite3

from holder_peer import Part, make_part


class Local:
    pass


class Other:
    pass


class UnknownParameter:
    def __init__(self, typ, pos):
        self.typ = typ
        self.typ.via_unannotated_parameter = pos


class Factories:
    def __init__(self, registry):
        self.made = make_part()
        self.made.via_factory_of_the_project = 1
        found = registry.lookup()
        self.found = found
        self.found.via_unknown_local = 1
        self.other = registry.current
        self.other.via_member_value = 1
        self.fallback = registry or Part()
        self.fallback.via_either_value = 1


class Conflicting:
    def __init__(self):
        self.mixed = Local()
        self.partly = Part()

    def rebind(self, value):
        self.mixed = Other()
        self.partly = value

    def use(self):
        self.mixed.via_two_types = 1
        self.partly.via_one_unknown_binding = 1


class Unpacked:
    def __init__(self, items, path):
        self.first, self.second = Local(), Local()
        self.first.via_tuple_target = 1
        self.looped = Local()
        for self.looped in items:
            self.looped.via_loop_target = 1
        self.handle = Local()
        with open(path) as self.handle:
            self.handle.via_with_target = 1
        self.walrus = (fresh := Local())
        self.walrus.via_walrus_value = 1
        if (bound := items.pop()) is not None:
            self.named = bound
            self.named.via_walrus_local = 1
        self.grown = Local()
        self.grown += items
        self.grown.via_augmented_holder = 1


class Inherits(Conflicting):
    def use(self):
        self.parents_holder.via_no_binding = 1


class Deeper:
    def __init__(self, items):
        self.outer = Local()
        self.outer.inner.via_deeper_target = 1
        self.items = items
        self.items[0].via_subscript = 1
        self.build().via_method_result = 1

    @classmethod
    def configure(cls, value):
        cls.holder = value
        cls.holder.via_cls_holder = 1


def outside_a_class(self):
    self.holder.via_holder_outside_a_class = 1


class Libraries:
    cursor: sqlite3.Cursor

    def __init__(self, path, conn: "sqlite3.Connection | None" = None):
        self.built = sqlite3.connect(path)
        self.built.via_library_call = 1
        self.given = conn
        self.given.via_library_parameter = 1
        self.cursor.via_library_field = 1


class ReadByVars:
    pass


class ReadByDict:
    pass


class ReadByName:
    pass


class Reader:
    def __init__(self):
        self.shown = ReadByVars()
        self.dumped = ReadByDict()
        self.looked = ReadByName()
        self.shown.via_holder_vars = 1
        self.dumped.via_holder_dict = 1
        self.looked.via_holder_getattr = 1

    def read(self, name):
        return vars(self.shown), self.dumped.__dict__, getattr(self.looked, name)


class Window:
    def __init__(self, rows, label):
        self.via_query_start = 1
        self.via_query_stop = 9
        self.via_fstring_text = 2
        self.via_adjacent_text = 3
        self.via_escaped_line = 4
        self.via_call_text = 5
        self.rows = rows.query("index > self.via_query_start and index < self.via_query_stop")
        title = f"{label} of self.via_fstring_text"
        formula = (
            "total / "
            "self.via_adjacent_text + 1"
        )
        script = "total\nself.via_escaped_line"
        rows.evaluate("round(self.via_call_text, 2)", title, formula, script)
