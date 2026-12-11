__all__ = ["a", "b"]
__all__ += ["c"]
other = ["a", "a"]
__all__ = ["a"] + names

# __all__ = [a, a]
text = "__all__ = [a, a]"
