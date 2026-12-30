import enum
from abc import ABC
from typing import Optional


class Settings:
    pass


class Derived(Settings):
    pass


class Base(ABC):
    pass


class Mode(enum.Enum):
    ON = 1


Settings.verbose_on_class = True
Settings().verbose_on_instance = True
Mode.label_on_enum = "on"


def on_parameter(config: Settings, maybe: Optional[Derived], quoted: "Base | None"):
    config.verbose_on_parameter = True
    maybe.verbose_on_optional = True
    quoted.verbose_on_quoted = True


def on_local():
    config = Settings()
    config.verbose_on_local = True


def on_narrowed(value):
    if isinstance(value, Settings):
        value.verbose_on_narrowed = True


class Holder:
    def fill(self):
        class Inner:
            pass

        Inner.verbose_on_nested = True
