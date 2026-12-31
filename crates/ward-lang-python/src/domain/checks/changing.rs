//! The calls whose answer changes from one run to another, so that a default must not keep it.
use super::helpers::{of_kinds, unwrap_any};
use super::scope_names::FileNames;
use crate::domain::syntax::words;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

/// Modules every call of which gives another value or depends on the machine.
const CHANGING_MODULES: &[&str] = &["random.", "secrets.", "numpy.random.", "tempfile.", "subprocess.", "glob."];

/// Calls that read a clock, the process, the environment, the file system or the host.
const CHANGING_CALLS: &[&str] = &[
    "time.time", "time.time_ns", "time.monotonic", "time.monotonic_ns", "time.perf_counter",
    "time.perf_counter_ns", "time.process_time", "time.process_time_ns", "time.thread_time",
    "time.thread_time_ns", "time.clock_gettime", "time.clock_gettime_ns",
    "datetime.datetime.now", "datetime.datetime.utcnow", "datetime.datetime.today", "datetime.date.today",
    "django.utils.timezone.now", "django.utils.timezone.localtime", "django.utils.timezone.localdate",
    "uuid.uuid1", "uuid.uuid4", "uuid.uuid6", "uuid.uuid7", "uuid.uuid8",
    "os.getcwd", "os.getcwdb", "os.getpid", "os.getppid", "os.getpgrp", "os.getuid", "os.geteuid",
    "os.getgid", "os.getegid", "os.getlogin", "os.urandom", "os.cpu_count", "os.getloadavg",
    "os.getenv", "os.environ.get", "os.environ.pop", "os.environ.setdefault", "os.environ.copy",
    "os.listdir", "os.scandir", "os.walk", "os.stat", "os.lstat", "os.popen", "os.system",
    "os.path.abspath", "os.path.realpath", "os.path.expanduser", "os.path.expandvars", "os.path.relpath",
    "os.path.exists", "os.path.lexists", "os.path.isfile", "os.path.isdir", "os.path.islink",
    "os.path.ismount", "os.path.getmtime", "os.path.getatime", "os.path.getctime", "os.path.getsize",
    "pathlib.Path.cwd", "pathlib.Path.home",
    "getpass.getuser", "getpass.getpass", "shutil.which", "shutil.disk_usage", "platform.node",
    "socket.gethostname", "socket.getfqdn", "socket.gethostbyname",
    "threading.get_ident", "threading.get_native_id",
    "multiprocessing.cpu_count", "os.process_cpu_count", "os.sched_getaffinity", "os.get_terminal_size",
    "os.uname", "os.access", "os.readlink", "os.getenvb",
    "sys.stdout.isatty", "sys.stdin.isatty", "sys.stdin.read", "sys.stdin.readline",
    "torch.cuda.is_available", "psutil.cpu_count", "pendulum.now", "arrow.now", "arrow.utcnow",
];

/// Calls of `time` that read the clock when no time is given.
const CLOCK_WHEN_OMITTED: &[&str] = &["time.localtime", "time.gmtime", "time.ctime", "time.asctime"];

/// Calls that only make a path absolute: the path of the file itself stays what it is.
const ANCHORING: &[&str] = &["os.path.abspath", "os.path.realpath"];

/// Built-in calls that read what is outside the program or move on an iterator.
const CHANGING_BUILTINS: &[&str] = &["input", "open", "next"];

/// Methods of a path that read the current or the home directory, or follow links.
const PATH_ANCHORS: &[&str] = &[".resolve", ".absolute", ".expanduser"];

/// Methods of a path that test or read the file system.
const PATH_READS: &[&str] = &[
    ".exists", ".is_file", ".is_dir", ".is_symlink", ".stat", ".lstat", ".read_text", ".read_bytes",
    ".iterdir", ".glob", ".rglob", ".samefile", ".owner", ".open",
];

const PATH_TYPES: &[&str] = &[
    "pathlib.Path", "pathlib.PurePath", "pathlib.PosixPath", "pathlib.WindowsPath", "pathlib.Path.cwd",
    "pathlib.Path.home",
];

/// How many assignments are followed to tell whether a name holds a path.
const FOLLOWED: usize = 8;

/// Whether the value makes, itself or in its arguments, a call whose answer changes.
pub(super) fn changing<'t>(file: &FileNames<'t>, value: &'t SyntaxNode, ancestors: &[&'t SyntaxNode]) -> bool {
    let calls = Calls { file, ancestors };
    let inside = of_kinds(value, &["atom_expr"]).into_iter().map(|visit| visit.node);
    std::iter::once(value).chain(inside).any(|call| calls.changes(call))
}

struct Calls<'a, 't> {
    file: &'a FileNames<'t>,
    ancestors: &'a [&'t SyntaxNode],
}

impl<'t> Calls<'_, 't> {
    fn changes(&self, call: &'t SyntaxNode) -> bool {
        let parts: Vec<String> = call.children.iter().map(text).collect();
        let Some(at) = parts.iter().position(|part| part.starts_with('(')) else { return false };
        self.builtin(&parts[..at]) || self.named(&parts[..at].concat(), call, at) || self.method_of_path(call, &parts)
    }

    /// `input(...)`, `open(...)` or `next(...)` where the file gives the name no other meaning.
    fn builtin(&self, callee: &[String]) -> bool {
        matches!(callee, [name] if CHANGING_BUILTINS.contains(&name.as_str())
            && self.file.lookup(self.ancestors, name).is_none())
    }

    /// Whether the callee means a listed function, the arguments being the trailer at `at`.
    fn named(&self, callee: &str, call: &'t SyntaxNode, at: usize) -> bool {
        let arguments = &call.children[at];
        self.file.meanings(self.ancestors, callee).iter().any(|name| {
            let anchored = ANCHORING.contains(&name.as_str()) && self.built_from_file(arguments);
            !anchored && is_changing(name, &text(arguments))
        })
    }

    /// A listed method called on a value that is a path.
    fn method_of_path(&self, call: &'t SyntaxNode, parts: &[String]) -> bool {
        parts.windows(2).enumerate().any(|(at, pair)| {
            let method = pair[0].as_str();
            let receiver = &call.children[..at];
            pair[1].starts_with('(')
                && (PATH_READS.contains(&method)
                    || PATH_ANCHORS.contains(&method) && !receiver.iter().any(|part| self.built_from_file(part)))
                && self.chain_of_path(receiver, FOLLOWED)
        })
    }

    /// Whether a chain such as `Path(x).parent` or `HERE.parent` starts with a path.
    fn chain_of_path(&self, chain: &'t [SyntaxNode], follow: usize) -> bool {
        let Some(head) = chain.first() else { return false };
        let callee: String = chain.iter().map(text).take_while(|part| !part.starts_with('(')).collect();
        let made = chain.iter().any(|part| text(part).starts_with('(')) && self.is_path_type(&callee);
        made || self.is_path(head, follow)
    }

    fn is_path_type(&self, written: &str) -> bool {
        self.file.means(self.ancestors, written, PATH_TYPES)
    }

    /// Whether the expression is a path, as far as the file shows.
    fn is_path(&self, value: &'t SyntaxNode, follow: usize) -> bool {
        let Some(follow) = follow.checked_sub(1) else { return false };
        let value = unwrap_any(value);
        // the unwrapping ends at the leaf of a name
        if value.kind == "NAME" {
            return self.holds_path(&text(value), follow);
        }
        if value.kind == "atom_expr" {
            return self.chain_of_path(&value.children, follow);
        }
        let parts = &value.children;
        let grouped = parts.first().is_some_and(|first| text(first) == "(");
        let joined = parts.iter().any(|part| text(part) == "/");
        (grouped || joined) && parts.iter().any(|part| self.is_path(part, follow))
    }

    /// Whether a name is annotated as a path or assigned one, once.
    fn holds_path(&self, name: &str, follow: usize) -> bool {
        self.file.lookup(self.ancestors, name).is_some_and(|(_, names)| {
            let annotated = names.bound.annotations.iter().any(|a| self.is_path_type(&text(a)));
            annotated || matches!(names.bound.values[..], [value] if self.is_path(value, follow))
        })
    }

    /// Whether the expression is built from `__file__`: it names it, or a name whose only
    /// assignment does.
    fn built_from_file(&self, part: &'t SyntaxNode) -> bool {
        words(part).iter().any(|word| {
            word == "__file__"
                || self.file.lookup(self.ancestors, word).is_some_and(|(_, names)| {
                    matches!(names.bound.values[..], [value] if words(value).iter().any(|one| one == "__file__"))
                })
        })
    }
}

/// Whether the call of `name` with the arguments as written gives a changing answer.
fn is_changing(name: &str, arguments: &str) -> bool {
    let inside = arguments.strip_prefix('(').and_then(|rest| rest.strip_suffix(')')).unwrap_or_default().trim();
    // `strftime(format)` reads the clock, `strftime(format, time)` does not
    CHANGING_MODULES.iter().any(|module| name.starts_with(module))
        || CHANGING_CALLS.contains(&name)
        || CLOCK_WHEN_OMITTED.contains(&name) && inside.is_empty()
        || name == "time.strftime" && !has_second_argument(inside)
}

fn has_second_argument(inside: &str) -> bool {
    let mut depth = 0_i32;
    let mut quote = None;
    inside.chars().any(|c| {
        match (quote, c) {
            (Some(open), _) if c == open => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(' | '[') => depth += 1,
            (None, ')' | ']') => depth -= 1,
            (None, ',') => return depth == 0,
            (None, _) => {}
        }
        false
    })
}
