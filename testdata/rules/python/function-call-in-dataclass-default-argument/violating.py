from dataclasses import dataclass


@dataclass
class Settings:
    name: str = "x"
    created: float = make_stamp()


@dataclass(frozen=True)
class Frozen:
    created: float = make_stamp()
