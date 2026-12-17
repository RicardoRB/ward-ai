from typing import Never, NoReturn


def stop() -> NoReturn: ...


def halt() -> Never: ...


a: int | None
note = "Never | int"
# Never | int
