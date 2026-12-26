//! Follows the summaries of [`super::holds`] from a method to the constructors and overloads it
//! calls, and tells what its result holds: a stream or writer over memory only, what one of its
//! arguments holds, or a field its object keeps.
use super::classes::Classes;
use super::hierarchy::Found;
use super::holds::{Arg, Summary, Value};
use super::jtype::JType;
use super::model::{CONSTRUCTOR, JvmMethod};
use super::overload::Argument;
use ward_analysis_api::domain::types::ResultHolds;

/// The JDK streams that live in memory and hold nothing to release.
pub(crate) const MEMORY_STREAMS: [&str; 6] = [
    "java.io.ByteArrayInputStream",
    "java.io.ByteArrayOutputStream",
    "java.io.CharArrayReader",
    "java.io.CharArrayWriter",
    "java.io.StringReader",
    "java.io.StringWriter",
];

/// The packages whose streams hold native memory of their own, so wrapping memory does not make
/// them memory.
pub(crate) const NATIVE_PACKAGES: [&str; 2] = ["java.util.zip.", "java.util.jar."];

const CLOSEABLE: &str = "java.lang.AutoCloseable";
/// How many calls and superclasses are followed.
const DEPTH: usize = 8;

impl Classes {
    pub(super) fn result_holds(&self, found: &Found<JvmMethod>) -> Option<ResultHolds> {
        self.holds_of(&found.owner.name, &found.member, DEPTH)
    }

    fn holds_of(&self, owner: &str, method: &JvmMethod, depth: usize) -> Option<ResultHolds> {
        let reader = Follow { classes: self, owner, method, depth: depth.checked_sub(1)? };
        match method.holds.as_deref()? {
            Summary::Returns(values) => agreed(values.iter().map(|v| reader.value(v))),
            Summary::Assigns(values) => agreed(values.iter().filter(|v| reader.matters(v)).map(|v| reader.value(v))),
        }
    }

    /// Whether the class, or one above it, holds native memory.
    fn holds_native_memory(&self, class: &str) -> bool {
        let mut name = class.to_owned();
        for _ in 0..DEPTH {
            if NATIVE_PACKAGES.iter().any(|package| name.starts_with(package)) {
                return true;
            }
            match self.find(&name).and_then(|found| found.superclass.as_ref().map(|s| s.erased_name().to_owned())) {
                Some(above) => name = above,
                None => return false,
            }
        }
        false
    }
}

/// The one thing every value holds, when there is a value.
fn agreed(mut values: impl Iterator<Item = Option<ResultHolds>>) -> Option<ResultHolds> {
    let first = values.next()??;
    values.all(|each| each == Some(first)).then_some(first)
}

/// What is known about a called method.
enum Called {
    /// No such method has a summary.
    Unread,
    /// Its summary, and what that says the result holds.
    Holds(Option<ResultHolds>),
}

/// Follows the values of one method of `owner`.
struct Follow<'a> {
    classes: &'a Classes,
    owner: &'a str,
    method: &'a JvmMethod,
    depth: usize,
}

impl Follow<'_> {
    fn value(&self, value: &Value) -> Option<ResultHolds> {
        match value {
            Value::Parameter(index) => Some(ResultHolds::Parameter(*index)),
            Value::Field => Some(ResultHolds::Owner),
            Value::New { class, args } => self.built(class, args),
            Value::Delegate { to_super, args } => {
                let class = if *to_super { self.superclass()? } else { self.owner.to_owned() };
                self.built(&class, args)
            }
            Value::Call { name, args } => match self.call(self.owner, name, args) {
                Called::Holds(held) => held,
                Called::Unread => None,
            },
            Value::Plain | Value::Unknown => None,
        }
    }

    fn superclass(&self) -> Option<String> {
        let owner = self.classes.find(self.owner)?;
        owner.superclass.as_ref().map(|s| s.erased_name().to_owned())
    }

    /// What `new class(args)` holds: what the constructor's body says, or, when it says nothing,
    /// what a wrapper's first argument holds.
    fn built(&self, class: &str, args: &[Arg]) -> Option<ResultHolds> {
        if self.classes.holds_native_memory(class) || !args.iter().skip(1).all(|a| self.harmless(&a.value)) {
            return None;
        }
        if MEMORY_STREAMS.contains(&class) {
            return Some(ResultHolds::Memory);
        }
        match self.call(class, CONSTRUCTOR, args) {
            Called::Holds(held) => held,
            Called::Unread => self.value(&args.first()?.value).filter(|held| *held != ResultHolds::Owner),
        }
    }

    /// What the method `name` of `class` that takes `args` holds in terms of this body.
    fn call(&self, class: &str, name: &str, args: &[Arg]) -> Called {
        let site = self.classes.self_type(class);
        let arguments: Vec<Argument> = args.iter().map(|a| Argument::of(a.ty.clone())).collect();
        let methods = self.classes.methods(&site, name);
        let read = self.classes.select(&methods, &arguments).filter(|chosen| chosen.member.holds.is_some());
        let Some(chosen) = read else { return Called::Unread };
        let held = self.classes.holds_of(&chosen.owner.name, &chosen.member, self.depth);
        Called::Holds(match held {
            Some(ResultHolds::Parameter(index)) if !chosen.member.is_varargs() => {
                args.get(index).and_then(|a| self.value(&a.value))
            }
            Some(ResultHolds::Parameter(_)) => None,
            other => other,
        })
    }

    /// Whether an argument beside the wrapped one opens nothing.
    fn harmless(&self, value: &Value) -> bool {
        match value {
            Value::Parameter(_) | Value::Field | Value::Plain => true,
            Value::New { class, .. } => !self.closeable(class) || self.value(value) == Some(ResultHolds::Memory),
            _ => false,
        }
    }

    /// Whether an assigned value may be a resource the object holds.
    fn matters(&self, value: &Value) -> bool {
        match value {
            Value::Parameter(index) => match self.method.params.get(*index) {
                Some(JType::Class { name, .. }) => self.closeable(name),
                _ => false,
            },
            Value::New { class, .. } => self.closeable(class),
            Value::Field | Value::Plain => false,
            _ => true,
        }
    }

    /// Whether the class is a resource, or is not known to be none.
    fn closeable(&self, class: &str) -> bool {
        self.classes.find(class).is_none() || self.classes.is_subclass(class, CLOSEABLE)
    }
}
