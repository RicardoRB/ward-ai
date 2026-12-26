import os


def g(x):
    return len(os.sep) + x
from enum import Enum


class Kind(Enum):
    PUBLIC = 1


type UserId = int


def scale[T: (int, float)](price: T, factor: T) -> T:
    return price * factor


def handle(kind, perms):
    match kind:
        case Kind.PUBLIC:
            return f"{', '.join([p for p in perms])}"
        case other:
            return other


class Box[T]:
    def get(self, item: T) -> T:
        self.last = item
        return item


def shape(point):
    match point:
        case [first, *rest] as whole:
            return first, rest, whole
        case {"k": Kind.PUBLIC, **extra}:
            return extra
        case Box(item=value):
            return value


def short(value, maxsize=10):
    return str(value)[:maxsize]


def show(value):
    return f"[{short(value, maxsize=42)}]"


class Mapping:
    def __init__(self, expected):
        self.expected = expected

    def __repr__(self):
        return f"approx({ ({k: str(v) for k, v in self.expected.items()})!r})"


def prefixed_literals(text, base64):
    first = f"={base64.b64encode(text.encode()).rstrip(b'=').decode()}"
    second = f'{text.rstrip(rb"=")}{text.strip(r"x")}{text.strip(B"y")}'
    return first, second


def underscored_numbers(n):
    return f"{n / 1_000_000:.1f}M {n * 0x_FF} {n + 1_0.5_0} {n * 1e1_0}"


def nested_f_strings(key, value, rows):
    label = f"{str(f'{key}={value}')}"
    same = f"{f"{key}" + value}"
    html = f"""<div>{"".join(f'''<span class="{c}">{t}</span>''' for c, t in rows)}</div>"""
    plain = f"{key + '''a } b'''}"
    return label, same, html, plain


def parenthesized_with(address):
    with (open(address) as one):
        one.read()
    with (open(address) as two, open(address) as three):
        two.read(three.read())
    with (open(address) as four,):
        four.read()


def names_that_start_with_await(call, awaitable):
    return call.await_args or awaitable


class ClassNamesInTypeParameters:
    Default = int
    Bound = str

    def method[T: Bound = Default](self, item: T, other: Default) -> Bound:
        return item, other

    class Inner[T = Default](Bound):
        item: T

    type Alias[T = Default] = list[T] | Bound

    def later[T = After](self, item: T) -> T:
        return item

    After = int


def forward_defaults[T = Later, U = list[T], V: Later = U](first: T, second: U) -> V:
    return first, second


class Later:
    pass
