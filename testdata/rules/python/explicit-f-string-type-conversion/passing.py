first = f"value {value!s}"
second = f"{value!r}"
third = f"{str(first, second)}"
fourth = f"{format(value)}"
fifth = "{str(value)}"
sixth = f"{{str(value)}}"
seventh = f"{str(value)!r}"
# f"{str(value)}" inside a comment
TEXT = '{str(value)}'
