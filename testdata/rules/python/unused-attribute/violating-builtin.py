import enum
from enum import Enum, StrEnum


class Shade(str, Enum):
    DARK = "dark"


Shade.fallback_shade = Shade.DARK


class Flavour(StrEnum):
    SWEET = "sweet"


Flavour.favourite_flavour = Flavour.SWEET


class Mode(enum.StrEnum):
    FAST = "fast"


Mode.preferred_mode = Mode.FAST


class Registry(dict):
    pass


registry = Registry()
registry.owner_team = "billing"


class Ledger(Registry):
    pass


Ledger.ledger_currency = "EUR"


class Amount(int):
    pass


Amount.amount_unit = "cent"


class Ratio(float):
    pass


Ratio().ratio_label = "share"


class Wave(complex):
    pass


Wave.wave_origin = "probe"


class Digest(bytes):
    pass


Digest.digest_algorithm = "sha256"


class Frame(bytearray):
    pass


Frame().frame_source = "socket"


class Pair(tuple):
    pass


Pair.pair_order = "key-first"


class Queue(list):
    pass


queue = Queue()
queue.queue_priority = 3


class Members(set):
    pass


Members.member_kind = "user"


class Keys(frozenset):
    pass


Keys().keys_scope = "global"


class JobFailed(Exception):
    pass


failure = JobFailed("boom")
failure.retry_hint = 30


class Halted(BaseException):
    pass


Halted().halted_stage = "load"
