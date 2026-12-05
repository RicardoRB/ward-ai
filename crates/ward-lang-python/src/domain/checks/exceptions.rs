//! The builtin exception hierarchy and the ancestors of an exception class.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

type Parents = BTreeMap<String, Vec<String>>;

const TOP: &[&str] = &[
    "BaseExceptionGroup",
    "GeneratorExit",
    "KeyboardInterrupt",
    "SystemExit",
    "Exception",
];

const UNDER_EXCEPTION: &[&str] = &[
    "ArithmeticError",
    "AssertionError",
    "AttributeError",
    "BufferError",
    "EOFError",
    "ImportError",
    "LookupError",
    "MemoryError",
    "NameError",
    "OSError",
    "ReferenceError",
    "RuntimeError",
    "StopAsyncIteration",
    "StopIteration",
    "SyntaxError",
    "SystemError",
    "TypeError",
    "ValueError",
    "Warning",
];

const BELOW: &[(&str, &[&str])] = &[
    (
        "ArithmeticError",
        &["FloatingPointError", "OverflowError", "ZeroDivisionError"],
    ),
    ("ImportError", &["ModuleNotFoundError"]),
    ("LookupError", &["IndexError", "KeyError"]),
    ("NameError", &["UnboundLocalError"]),
    (
        "OSError",
        &[
            "BlockingIOError",
            "ChildProcessError",
            "ConnectionError",
            "FileExistsError",
            "FileNotFoundError",
            "InterruptedError",
            "IsADirectoryError",
            "NotADirectoryError",
            "PermissionError",
            "ProcessLookupError",
            "TimeoutError",
        ],
    ),
    (
        "ConnectionError",
        &[
            "BrokenPipeError",
            "ConnectionAbortedError",
            "ConnectionRefusedError",
            "ConnectionResetError",
        ],
    ),
    (
        "RuntimeError",
        &[
            "NotImplementedError",
            "PythonFinalizationError",
            "RecursionError",
        ],
    ),
    ("SyntaxError", &["IndentationError"]),
    ("IndentationError", &["TabError"]),
    ("ValueError", &["UnicodeError"]),
    (
        "UnicodeError",
        &[
            "UnicodeDecodeError",
            "UnicodeEncodeError",
            "UnicodeTranslateError",
        ],
    ),
    (
        "Warning",
        &[
            "BytesWarning",
            "DeprecationWarning",
            "EncodingWarning",
            "FutureWarning",
            "ImportWarning",
            "PendingDeprecationWarning",
            "ResourceWarning",
            "RuntimeWarning",
            "SyntaxWarning",
            "UnicodeWarning",
            "UserWarning",
        ],
    ),
];

static BUILTIN_PARENTS: LazyLock<Parents> = LazyLock::new(|| {
    let mut parents = Parents::new();
    parents.insert("BaseException".to_owned(), Vec::new());
    for name in TOP {
        parents.insert((*name).to_owned(), vec!["BaseException".to_owned()]);
    }
    parents.insert(
        "ExceptionGroup".to_owned(),
        vec!["BaseExceptionGroup".to_owned(), "Exception".to_owned()],
    );
    for name in UNDER_EXCEPTION {
        parents.insert((*name).to_owned(), vec!["Exception".to_owned()]);
    }
    for (base, names) in BELOW {
        for name in *names {
            parents.insert((*name).to_owned(), vec![(*base).to_owned()]);
        }
    }
    parents
});

/// The name an alias of `OSError` stands for, or the name itself.
#[must_use]
pub fn canonical(name: &str) -> &str {
    match name {
        "EnvironmentError" | "IOError" => "OSError",
        other => other,
    }
}

fn parents_of(name: &str, module_bases: &BTreeMap<String, Vec<String>>) -> Vec<String> {
    module_bases
        .get(name)
        .or_else(|| BUILTIN_PARENTS.get(name))
        .cloned()
        .unwrap_or_default()
}

/// Every class above `name`, following the classes of the module before the builtins.
#[must_use]
pub fn ancestors(name: &str, module_bases: &BTreeMap<String, Vec<String>>) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut pending = parents_of(canonical(name), module_bases);
    while let Some(current) = pending.pop() {
        let current = canonical(&current).to_owned();
        if !found.contains(&current) {
            pending.extend(parents_of(&current, module_bases));
            found.insert(current);
        }
    }
    found
}
