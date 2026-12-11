# Differential of the Python rules converted by #1032 (#1031)

#1032 replaced the `text` and `*-text` keys of `forbidden-node` rule bodies with syntax-tree
shapes (see `1032-forbidden-node-text.md`). 230 Python rule ids changed that way: every id whose
body at `c3bb8fd1f` (0.13.0) held a text key and whose body now holds none.

The counts below are the per-rule findings of the committed corpus reports, at `c3bb8fd1f`
("before") and now, over Healthchecks 5.0.3 (group `python`) and CTFd 3.8.9 (group `flask`). Only
converted rules whose count differs are listed; every other converted rule reports the same count
in both reports. The reports are regenerated from a real run of the relabelled corpora (#1031), so
a count that moved can come from the conversion or from a #1031 rule change; each row says which.
The reports also hold more rules now than before (the strict preset grew), so a rule that is new is
not a converted one.

## Healthchecks (`python`)

| Rule | Before | Now | Why |
|---|---|---|---|
| avoid-inline-conditionals | 70 | 53 | The text pattern matched `if` ... `else` anywhere in the text of a `test` node, including inside a nested string or a lambda body; the shape needs the `x if c else y` form at the node itself. |
| consider-ternary-expression | 7 | 9 | The text pattern needed the one-line form of both branches; the shape also matches branches written as an indented block and dotted assignment targets. |
| consider-using-dict-items | 1 | 0 | The text pattern matched `d[k]` as a substring of any text in the body; the shape needs a subscript of the looped dict by the loop variable. |
| consider-using-in | 0 | 1 | The text pattern took only word operands; the shape compares the same operand tree on both sides of `or`, so an attribute operand is found. |
| consider-using-tuple | 16 | 15 | A list display that is the loop source of a nested comprehension no longer counts through the text lookahead; the shape asks for a list of two or more items directly after `in`. |
| f-string-in-exception | 17 | 16 | The text pattern also matched an f-string that begins a longer string expression; the shape needs the f-string as the first argument. |
| use-implicit-booleaness-not-comparison | 1 | 3 | The old name lookups read the joined text of the scope and missed a name bound by an annotated assignment; the shape finds the empty-literal binding in the tree. |
| use-maxsplit-arg | 9 | 8 | The text pattern matched a `split` that was a plain argument of another call; the shape needs the index on the `split` call itself. |
| useless-expression | 1 | 0 | A #1031 change, not the conversion: an attribute read is exempt, because a property can run code. |

No change in count: avoid-star-import 1, bad-builtin 1, bad-classmethod-argument 1,
consider-using-f-string 11, consider-using-get 1, hardcoded-bind-all-interfaces 1, illegal-catch 4,
logging-f-string 3, magic-number 71, private-member-access 14, raw-string-in-exception 69,
unspecified-encoding 2, use-implicit-booleaness-not-len 1, weak-password-hash 1,
zip-without-explicit-strict 4.

## CTFd (`flask`)

| Rule | Before | Now | Why |
|---|---|---|---|
| assert-tuple | 2 | 0 | Both findings were an `assert (a == b), message` split over lines; the text pattern read the comma of the message as a tuple. The shape needs a parenthesised tuple as the tested value. Relabelled by reading the source. |
| avoid-inline-conditionals | 70 | 52 | As in Healthchecks: `if` ... `else` inside a nested string or lambda no longer matches. |
| consider-ternary-expression | 22 | 48 | As in Healthchecks: branches written as an indented block and dotted targets are found. |
| consider-using-in | 2 | 1 | Two findings on adjacent lines of one condition now report once, at the `or` node. |
| raw-string-in-exception | 64 | 59 | The text pattern matched a name that merely begins with a quote-like text; the shape needs a string token as the first argument. |
| redefined-builtin | 22 | 8 | The text pattern matched a built-in name followed by `:` anywhere, such as a dict key, a slice, or a keyword argument; the shape matches an assignment target or a parameter only. |
| request-without-timeout | 1 | 0 | The old finding was a call whose `timeout=1.0` followed a nested call: the text lookahead stopped at the first `)`. The shape finds the keyword argument. Relabelled by reading the source. |
| super-with-arguments | 45 | 42 | A #1031 change: ancestor captures make the rule require the class named in `super(...)` to be the enclosing class. |
| type-comparison | 3 | 7 | The text pattern needed `type(...)` directly before the operator; the shape also matches it as the right operand and with a dotted left side. |
| unnecessary-negation | 1 | 0 | A #1031 change: a negated ordering comparison is reported only when an operand is a number, since a negated `<` on other types is not the opposite comparison. |
| unspecified-encoding | 10 | 8 | A #1031 change: a call with `mode=` as a keyword argument (a binary mode) is exempt. |
| use-maxsplit-arg | 2 | 1 | As in Healthchecks. |

No change in count: bad-builtin 2, bad-staticmethod-argument 1, broad-exception-raised 10,
consider-using-dict-items 4, consider-using-f-string 100, consider-using-tuple 3,
dict-get-with-none-default 3, django-insecure-settings 2, dot-format-in-exception 3,
f-string-in-exception 12, flask-debug-true 2, illegal-catch 14, in-dict-keys 5, magic-number 1291,
prefer-typing-namedtuple 5, private-member-access 1, set-attr-with-constant 3,
simplifiable-if-expression 1, simplify-boolean-return 3, subprocess-without-shell-equals-true 1,
true-false-comparison 10, use-implicit-booleaness-not-comparison 1, use-implicit-booleaness-not-len 1,
use-sequence-for-iteration 1, useless-object-inheritance 8, zip-without-explicit-strict 4.

## Did a Python security rule lose a real finding?

No. Every converted security rule reports the same count as 0.13.0 on both corpora
(django-insecure-settings 2, flask-debug-true 2, hardcoded-bind-all-interfaces 1,
subprocess-without-shell-equals-true 1, weak-password-hash 1), and the converted rules that report
nothing in both runs still report nothing. The one security count that fell is
request-without-timeout 1 to 0, a false positive of the text lookahead (see above), not a lost
finding. Two security rules that #1032 did not convert changed: `sql-string-formatting` and
`hashlib-insecure-hash-function` report the same findings as before, now labelled `tp`.

## Rules changed by the relabelling of #1031

These are not conversions; they were changed so that each rule meets its precision minimum on the
relabelled sample (`docs/adr/0001-false-positive-policy.md`). Each has a `passing` fixture from
scratch, and no rule was demoted, suppressed or excluded.

| Rule | Change |
|---|---|
| builtin-variable-shadowing | A class-body attribute hides no built-in. |
| collection-literal-concatenation | A list comprehension is not a list literal. |
| constant-name | Alembic revision identifiers of a migration module are exempt. |
| unused-import | A `# noqa` (blanket or F401) on the import is honoured. |
| raise-within-try | Reported only when a handler is broad, bare, or names the raised or a built-in base class. |
| raise-without-from-inside-except | `raise <caught name>` re-raises and is skipped. |
| suspicious-mark-safe-usage | A pure string-literal argument is not flagged. |
| suspicious-xml-sax-import | `xml.sax.saxutils` is exempt. |
| suspicious-subprocess-import | Reported only for a non-list argument or `shell=True`. |
| assert | Only inside a function or class, and not in a `TestCase` class. |
| trailing-comment | Comments are read from the tokens, so `#` inside a string, f-string or prefixed string is not a comment (`Target::Trailing` of the text-match check). |
| module-import-not-at-top-of-file | A compound statement that holds the import is not reported. |
| super-with-arguments, unnecessary-negation, unnecessary-dict-comprehension-for-iterable, unspecified-encoding, useless-expression | Narrowed as in the tables above. |
| local-variable-name | A new native check; a name bound to a class is allowed by the contract. |
| naming | A subscripted union term of a type alias is allowed. |
| attribute-defined-outside-init | Annotated class and instance assignments count as definitions. |
| inconsistent-return-statements | `abort` and `flask.abort` end a path. |
| possibly-used-before-assignment | Loops seeded to run once, loops over a name filled with literals, and a read guarded by the same `if` test as an earlier binding are not reported. |
| too-many-try-statements | Counts top-level statements of the body. |
| variable-declaration-usage-distance | A later write counts as the first use. |
| ungrouped-imports | An import inside a compound statement or function is skipped. |
| wrong-import-order | Former standard-library modules (`distutils`, `imp`, `cgi`, ...) are standard. |
| parameter-count | A `*args` or `**kwargs` parameter is not counted (`skip-after` metric key). |
| undefined-loop-variable | A loop over a name that holds a non-empty literal always runs. |

Open: the first-use rule of `variable-declaration-usage-distance` and the filled-name heuristic of
`possibly-used-before-assignment` are approximations (a later `.clear()` is not followed); both
carry a `shortcut:` comment.
