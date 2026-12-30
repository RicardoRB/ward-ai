from enum import Enum

from vendor.records import Record


class Shade(str, Enum):
    DARK = "dark"


Shade.fallback_shade = Shade.DARK


class Registry(dict):
    pass


registry = Registry()
registry.owner_team = "billing"


class Queue(list):
    pass


queue = Queue()
queue.queue_priority = 3


class Invoice(str, Record):
    pass


Invoice.invoice_table = "invoices"


class Basket(dict, Record):
    pass


Basket().basket_table = "baskets"


class Child(Invoice):
    pass


Child.child_table = "children"


class JobFailed(Exception):
    pass


failure = JobFailed()
failure.args = ("replaced",)


class Timeout(JobFailed):
    def __init__(self):
        super().__init__()
        self.args = ("timed out",)


Timeout.args = ()


class Halted(BaseException):
    pass


Halted().args = ()


class Refused(ValueError):
    pass


Refused().refusal_code = 2


print(Shade.fallback_shade, registry.owner_team, queue.queue_priority)
