//! The names of the special methods that Python defines, which the checks on method names share.

/// The special methods that Python and its standard library define, in alphabetical order.
pub(super) const CORE: &[&str] = &[
    "__abs__", "__add__", "__aenter__", "__aexit__", "__aiter__", "__and__", "__anext__",
    "__await__", "__bool__", "__bytes__", "__call__", "__ceil__", "__complex__", "__contains__",
    "__copy__", "__deepcopy__", "__del__", "__delattr__", "__delete__", "__delitem__", "__dir__",
    "__divmod__", "__enter__", "__eq__", "__exit__", "__float__", "__floor__", "__floordiv__",
    "__format__", "__fspath__", "__ge__", "__get__", "__getattr__", "__getattribute__",
    "__getitem__", "__getnewargs__", "__getnewargs_ex__", "__getstate__", "__gt__", "__hash__",
    "__iadd__", "__iand__", "__ifloordiv__", "__ilshift__", "__imatmul__", "__imod__", "__imul__",
    "__index__", "__init__", "__init_subclass__", "__instancecheck__", "__int__", "__invert__",
    "__ior__", "__ipow__", "__irshift__", "__isub__", "__iter__", "__itruediv__", "__ixor__",
    "__le__", "__len__", "__length_hint__", "__lshift__", "__lt__", "__matmul__", "__missing__",
    "__mod__", "__mul__", "__ne__", "__neg__", "__new__", "__or__", "__pos__", "__post_init__",
    "__pow__", "__radd__", "__rand__", "__rdivmod__", "__reduce__", "__reduce_ex__", "__repr__",
    "__reversed__", "__rfloordiv__", "__rlshift__", "__rmatmul__", "__rmod__", "__rmul__",
    "__ror__", "__round__", "__rpow__", "__rrshift__", "__rshift__", "__rsub__", "__rtruediv__",
    "__rxor__", "__set__", "__set_name__", "__setattr__", "__setitem__", "__setstate__", "__str__",
    "__sub__", "__subclasscheck__", "__subclasses__", "__truediv__", "__trunc__", "__xor__",
];
