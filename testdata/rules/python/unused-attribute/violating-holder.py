import dataclasses
from typing import Optional

from owned_peer import Part, Sheet


class Local:
    pass


class Owner:
    part: Part
    spare = None

    def __init__(self, given: Local, text: 'Optional["Local"]', value):
        self.never_on_self = value
        self.built = Local()
        self.built.never_on_built = value
        self.imported = Sheet()
        self.imported.never_on_imported = value
        self.annotated: Local = value
        self.annotated.never_on_annotated = value
        self.part.never_on_class_field = value
        self.given = given
        self.given.never_on_parameter = value
        self.quoted = text
        self.quoted.never_on_quoted = value
        local = Sheet()
        self.through = local
        self.through.never_on_local = value
        self.spare = None
        self.spare = Local()
        self.spare.never_beside_none = value

    def narrow(self, thing):
        if isinstance(thing, Local):
            self.narrowed = thing
            self.narrowed.never_on_narrowed = 1

    @classmethod
    def configure(cls):
        cls.shared = Local()
        cls.shared.never_on_cls_holder = 1


@dataclasses.dataclass
class Record:
    part: Part = dataclasses.field(default_factory=Part)

    def fill(self):
        self.part.never_on_dataclass_field = 1


class Spelling:
    """Uses self.only_in_docstring to filter."""

    def __init__(self, rows):
        """Reads self.only_in_docstring."""
        self.only_in_docstring = 1
        self.only_after_a_word = 2
        self.only_after_a_dot = 3
        self.only_without_self = 4
        self.rows = rows.query("myself.only_after_a_word > x.self.only_after_a_dot > only_without_self")
