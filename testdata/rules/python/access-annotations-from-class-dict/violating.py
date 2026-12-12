class Box:
    value: int


hints = Box.__dict__["__annotations__"]
other = Box.__dict__.get("__annotations__")
