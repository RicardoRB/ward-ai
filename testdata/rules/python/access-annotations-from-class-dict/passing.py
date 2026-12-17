import inspect


class Box:
    value: int


hints = inspect.get_annotations(Box)
names = Box.__dict__["other"]
copy = Box.__dict__.get("value")
# Box.__dict__["__annotations__"] inside a comment
TEXT = 'Box.__dict__["__annotations__"]'
