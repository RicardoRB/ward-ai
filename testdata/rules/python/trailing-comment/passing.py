# note
x = 1
s = "a # b"
def f():
    """See the page.

    https://example.org/page.py#L37
    """
    return 1
tag = f"item #{x}"
raw = rb"a # b"
y = compute()  # type: ignore[attr-defined]
z = load()  # noqa: F401
if TYPE_CHECKING:  # pragma: no cover
    pass
call(
    x,
)  # done
values = [
    x,
]  # end of the values
mapping = {
    x: 1,
}  # end of the mapping
