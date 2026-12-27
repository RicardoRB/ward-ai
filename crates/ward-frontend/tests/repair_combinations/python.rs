//! Python: top-level statements.

use crate::support::Forms;
use ward_frontend::infrastructure::python::PythonFrontend;

const REPAIRED: &[&str] = &[
    // Type parameter defaults.
    "class Box[T = int]:\n    pass",
    "def pick[T: int = bool, **P = [int, str]](a: T) -> T:\n    return a",
    "type Alias[T = list[int]] = dict[str, T]",
    "class Star[*Ts = *tuple[int, str]]:\n    pass",
    // Shapes the builder regroups or renames.
    "print >> sys.stderr, total",
    "with (open(a) as f, open(b) as g):\n    pass",
    "from __future__ import annotations",
    "*t[0], d = c",
    "(*f(x).a, d) = c",
];

const USUAL: &[&str] = &[
    "class Plain[T]:\n    value: T",
    "def keywords(a=1, *args, b=2, **kwargs):\n    return a",
    "def generic[T](x: T = None) -> T:\n    return x",
    "type = int\nclass_ = type(x)",
    "lambda_ = lambda a=[1], *b: a",
    "x = y = 1\nx += 2\nif x == 1: pass",
    "match command:\n    case [a, *rest] if a:\n        pass\n    case {'k': v, **others}:\n        pass\n    case Point(x=0) | _:\n        pass",
    "async def run():\n    await a.b(c)\n    async with d as e:\n        pass\n    async for f in g:\n        break",
    "for type in types:\n    if type in seen:\n        continue\n    else:\n        break",
    "text = 'class A[T = int]:'\n# def f[T = int](): pass",
    "print(a, sep='=', file=b)",
    "table = {k: v for k, v in pairs if k != '='}",
    "with open(a) as f, open(b) as g:\n    pass",
    "def gen():\n    x = yield\n    yield from x",
    "try:\n    pass\nexcept* ValueError as e:\n    raise e from None\nfinally:\n    pass",
    "doc = f'{value!r:>{width}} {x=}'",
    "@dataclass(frozen=True)\nclass Data(Base, metaclass=Meta):\n    size: int = 0",
    "if (n := len(a)) > 10:\n    del a[1:n]",
];

const FORMS: Forms = Forms {
    repaired: REPAIRED,
    usual: USUAL,
    headers: &[],
    not_read: &[],
    other_tree: &[],
    not_read_together: &[],
    containers: &["file_input"],
};

#[test]
fn a_python_repair_changes_only_its_own_form() {
    FORMS.assert_pairs(&PythonFrontend::shape_text);
}

#[test]
fn every_python_form_together_reads_as_each_alone() {
    FORMS.assert_together(&PythonFrontend::shape_text);
}
