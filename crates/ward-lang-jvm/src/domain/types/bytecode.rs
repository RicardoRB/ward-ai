//! Reads what a compiled `equals(Object)` does from its instructions (JVMS chapter 6), for the
//! shapes `javac` gives the source forms. Code it cannot decode gives nothing.
use super::model::{OnlyReturn, RawEquals};
use std::collections::BTreeSet;

const ALOAD: u8 = 0x19;
const ALOAD_0: u8 = 0x2a;
const ALOAD_1: u8 = 0x2b;
const ICONST_0: u8 = 0x03;
const ICONST_1: u8 = 0x04;
const IFEQ: u8 = 0x99;
const IFNE: u8 = 0x9a;
const IF_ACMPEQ: u8 = 0xa5;
const IF_ACMPNE: u8 = 0xa6;
const TABLESWITCH: u8 = 0xaa;
const LOOKUPSWITCH: u8 = 0xab;
const IRETURN: u8 = 0xac;
const INVOKEVIRTUAL: u8 = 0xb6;
const INVOKESPECIAL: u8 = 0xb7;
const INVOKEINTERFACE: u8 = 0xb9;
const IINC: u8 = 0x84;
const WIDE: u8 = 0xc4;
const EQUALS_DESCRIPTOR: &str = "(Ljava/lang/Object;)Z";
const CLASS_DESCRIPTOR: &str = "()Ljava/lang/Class;";
/// The instructions of `return this == o;` after the two loads.
const IDENTITY_TAIL: [u8; 9] = [IF_ACMPNE, 0x00, 0x07, 0x04, 0xa7, 0x00, 0x04, ICONST_0, IRETURN];
/// The bytes of a switch table entry and of its default.
const WORD: usize = 4;

/// The header of a `tableswitch`: its default, its low and its high value.
const TABLE_HEADER: usize = 3 * WORD;
/// The lengths of instructions, the opcode included, by the operands they have.
const BYTE_OPERAND: usize = 2;
const INDEX_OPERAND: usize = 3;
const INDEX_AND_BYTE: usize = 4;
const LONG_OPERAND: usize = 5;
const WIDE_LOCAL: usize = 4;
const WIDE_INCREMENT: usize = 6;
/// The instructions of `getClass() == o.getClass()`: two loads, two calls and a branch.
const CLASS_COMPARISON: usize = 5;

/// A method an instruction refers to.
pub(super) struct MethodRef {
    pub owner: String,
    pub name: String,
    pub descriptor: String,
}

/// The method a constant pool index stands for.
pub(super) type Resolve<'a> = dyn Fn(u16) -> Option<MethodRef> + 'a;

#[derive(Debug, Clone, Copy)]
struct Instruction<'a> {
    at: usize,
    opcode: u8,
    operands: &'a [u8],
}

impl Instruction<'_> {
    fn index(&self) -> Option<u16> {
        Some(u16::from_be_bytes([*self.operands.first()?, *self.operands.get(1)?]))
    }

    /// Where a branch with a two byte offset goes.
    fn target(&self) -> Option<usize> {
        let offset = i16::from_be_bytes([*self.operands.first()?, *self.operands.get(1)?]);
        self.at.checked_add_signed(isize::from(offset))
    }

    fn is_branch(&self) -> bool {
        matches!(self.opcode, 0x99..=0xa8 | 0xc6..=0xc9)
    }

    /// The local an `aload` pushes.
    fn loaded(&self) -> Option<u8> {
        match self.opcode {
            ALOAD_0 => Some(0),
            ALOAD_1 => Some(1),
            ALOAD => self.operands.first().copied(),
            _ => None,
        }
    }
}

/// The length of the instruction at `at`, its opcode included.
fn length(code: &[u8], at: usize) -> Option<usize> {
    Some(match *code.get(at)? {
        TABLESWITCH => table_length(code, at)?,
        LOOKUPSWITCH => lookup_length(code, at)?,
        WIDE => wide_length(*code.get(at + 1)?),
        opcode => fixed_length(opcode)?,
    })
}

fn wide_length(widened: u8) -> usize {
    if widened == IINC { WIDE_INCREMENT } else { WIDE_LOCAL }
}

fn fixed_length(opcode: u8) -> Option<usize> {
    Some(match opcode {
        0x10 | 0x12 | 0x15..=0x19 | 0x36..=0x3a | 0xa9 | 0xbc => BYTE_OPERAND,
        0x11 | 0x13 | 0x14 | IINC | 0x99..=0xa8 | 0xb2..=0xb8 | 0xbb | 0xbd | 0xc0 | 0xc1 | 0xc6 | 0xc7 => INDEX_OPERAND,
        0xc5 => INDEX_AND_BYTE,
        0xb9 | 0xba | 0xc8 | 0xc9 => LONG_OPERAND,
        0x00..=0xc3 => 1,
        _ => return None,
    })
}

fn word(code: &[u8], at: usize) -> Option<i64> {
    let bytes = code.get(at..at.checked_add(WORD)?)?;
    Some(i64::from(i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])))
}

/// Where the operands of a switch at `at` start, after the padding to a multiple of four.
fn aligned(at: usize) -> usize {
    (at + WORD) / WORD * WORD
}

fn table_length(code: &[u8], at: usize) -> Option<usize> {
    let start = aligned(at);
    let low = word(code, start + WORD)?;
    let high = word(code, start + 2 * WORD)?;
    let entries = usize::try_from(high.checked_sub(low)?.checked_add(1)?).ok()?;
    (start - at + TABLE_HEADER).checked_add(entries.checked_mul(WORD)?)
}

fn lookup_length(code: &[u8], at: usize) -> Option<usize> {
    let start = aligned(at);
    let pairs = usize::try_from(word(code, start + WORD)?).ok()?;
    (start - at + 2 * WORD).checked_add(pairs.checked_mul(2 * WORD)?)
}

fn decode(code: &[u8]) -> Option<Vec<Instruction<'_>>> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < code.len() {
        let end = at.checked_add(length(code, at)?)?;
        found.push(Instruction { at, opcode: code[at], operands: code.get(at + 1..end)? });
        at = end;
    }
    Some(found)
}

fn invoked(instruction: &Instruction<'_>, opcodes: &[u8], resolve: &Resolve<'_>) -> Option<MethodRef> {
    opcodes.contains(&instruction.opcode).then(|| instruction.index()).flatten().and_then(resolve)
}

fn is_super_equals(instruction: &Instruction<'_>, resolve: &Resolve<'_>) -> bool {
    invoked(instruction, &[INVOKESPECIAL], resolve).is_some_and(|m| m.name == "equals" && m.descriptor == EQUALS_DESCRIPTOR)
}

fn loads_this_and_argument(first: &Instruction<'_>, second: &Instruction<'_>) -> bool {
    matches!((first.loaded(), second.loaded()), (Some(0), Some(1)) | (Some(1), Some(0)))
}

fn is_identity(all: &[Instruction<'_>], code: &[u8]) -> bool {
    matches!(all, [first, second, ..] if loads_this_and_argument(first, second)) && code.get(2..) == Some(&IDENTITY_TAIL)
}

fn asks_super_only(all: &[Instruction<'_>], resolve: &Resolve<'_>) -> bool {
    matches!(all, [this, argument, call, end]
        if this.loaded() == Some(0) && argument.loaded() == Some(1) && is_super_equals(call, resolve) && end.opcode == IRETURN)
}

fn compares_class(all: &[Instruction<'_>], resolve: &Resolve<'_>) -> bool {
    let gets_class = |i: &Instruction<'_>| invoked(i, &[INVOKEVIRTUAL], resolve).is_some_and(|m| m.name == "getClass" && m.descriptor == CLASS_DESCRIPTOR);
    all.windows(CLASS_COMPARISON).any(|w| {
        loads_this_and_argument(&w[0], &w[2]) && gets_class(&w[1]) && gets_class(&w[3]) && matches!(w[4].opcode, IF_ACMPEQ | IF_ACMPNE)
    })
}

/// Whether the instructions from `at` on return false at once.
fn returns_false(all: &[Instruction<'_>], at: usize) -> bool {
    let mut from = all.iter().skip_while(|i| i.at < at);
    from.next().is_some_and(|i| i.opcode == ICONST_0 && i.at == at) && from.next().is_some_and(|i| i.opcode == IRETURN)
}

/// Whether the `ireturn` at position `at` cannot give true unless the objects are equal anyway: it
/// returns a `false` that no branch goes around, or it is the `return true` of `this == o`.
fn harmless_return(all: &[Instruction<'_>], at: usize) -> bool {
    let rejects = at.checked_sub(1).is_some_and(|before| all[before].opcode == ICONST_0)
        && !all.iter().any(|i| i.is_branch() && i.target() == Some(all[at].at));
    rejects
        || matches!(&all[at.saturating_sub(4)..at], [first, second, branch, pushed]
            if loads_this_and_argument(first, second) && branch.opcode == IF_ACMPNE && pushed.opcode == ICONST_1)
}

/// Whether the call of `super.equals` at position `call` returns false when it is false, no branch
/// before it goes past it to anything but a `return false`, and no return before it can give true.
fn needed(all: &[Instruction<'_>], call: usize) -> bool {
    let Some(branch) = all.get(call + 1) else { return false };
    let checked = match branch.opcode {
        IFEQ => branch.target().is_some_and(|t| returns_false(all, t)),
        IFNE => all.get(call + 2).is_some_and(|next| returns_false(all, next.at)),
        _ => false,
    };
    checked
        && all[..call].iter().all(|i| {
            !matches!(i.opcode, TABLESWITCH | LOOKUPSWITCH)
                && (!i.is_branch() || i.target().is_some_and(|t| t <= all[call].at || returns_false(all, t)))
        })
        && all[..call].iter().enumerate().all(|(at, i)| i.opcode != IRETURN || harmless_return(all, at))
}

fn requires_super(all: &[Instruction<'_>], resolve: &Resolve<'_>) -> bool {
    all.iter().enumerate().any(|(at, i)| is_super_equals(i, resolve) && needed(all, at))
}

/// The methods without parameters of the `owners` the instructions call.
fn called(all: &[Instruction<'_>], owners: &[&str], resolve: &Resolve<'_>) -> Vec<String> {
    all.iter()
        .filter_map(|i| invoked(i, &[INVOKEVIRTUAL, INVOKEINTERFACE], resolve))
        .filter(|m| m.descriptor.starts_with("()") && owners.contains(&m.owner.as_str()))
        .map(|m| m.name)
        .collect()
}

/// What the `equals(Object)` with the instructions `code` does. `owners` are the class and its
/// direct supertypes, and `accessor` gives the instructions of a method without parameters of the
/// class.
pub(super) fn equals_summary<'a>(code: &[u8], owners: &[&str], resolve: &Resolve<'_>, accessor: &dyn Fn(&str) -> Option<&'a [u8]>) -> Option<RawEquals> {
    let all = decode(code)?;
    let mut accessors = BTreeSet::new();
    let mut pending = called(&all, owners, resolve);
    while let Some(name) = pending.pop() {
        if accessors.insert(name.clone()) {
            let next = accessor(&name).and_then(decode).unwrap_or_default();
            pending.extend(called(&next, owners, resolve));
        }
    }
    Some(RawEquals {
        only: if is_identity(&all, code) {
            Some(OnlyReturn::Identity)
        } else {
            asks_super_only(&all, resolve).then_some(OnlyReturn::AsksSuper)
        },
        compares_class: compares_class(&all, resolve),
        requires_super: requires_super(&all, resolve),
        accepts: Vec::new(),
        accessors: accessors.into_iter().collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pool(index: u16) -> Option<MethodRef> {
        let (owner, name, descriptor) = match index {
            1 => ("java.lang.Object", "equals", EQUALS_DESCRIPTOR),
            2 => ("java.lang.Object", "getClass", CLASS_DESCRIPTOR),
            3 => ("p.C", "key", "()I"),
            4 => ("p.C", "left", "()I"),
            5 => ("p.Other", "size", "()I"),
            _ => return None,
        };
        Some(MethodRef { owner: owner.to_owned(), name: name.to_owned(), descriptor: descriptor.to_owned() })
    }

    fn summary(code: &[u8]) -> RawEquals {
        equals_summary(code, &["p.C"], &pool, &|_| None).expect("decodable")
    }

    #[test]
    fn a_comparison_with_this_is_identity() {
        let identity = [0x2a, 0x2b, 0xa6, 0x00, 0x07, 0x04, 0xa7, 0x00, 0x04, 0x03, 0xac];
        assert_eq!(summary(&identity).only, Some(OnlyReturn::Identity));
        let reversed = [0x2b, 0x2a, 0xa6, 0x00, 0x07, 0x04, 0xa7, 0x00, 0x04, 0x03, 0xac];
        assert_eq!(summary(&reversed).only, Some(OnlyReturn::Identity));
        let not = [0x2a, 0x2b, 0xa5, 0x00, 0x07, 0x04, 0xa7, 0x00, 0x04, 0x03, 0xac];
        assert_eq!(summary(&not).only, None);
    }

    #[test]
    fn asking_the_inherited_equals_is_told_apart_from_requiring_it() {
        let only = summary(&[0x2a, 0x2b, 0xb7, 0, 1, 0xac]);
        assert!(only.only == Some(OnlyReturn::AsksSuper) && !only.requires_super);
        // if (!super.equals(o)) return false; return true;
        let guard = summary(&[0x2a, 0x2b, 0xb7, 0, 1, 0x9a, 0, 5, 0x03, 0xac, 0x04, 0xac]);
        assert!(guard.requires_super && guard.only.is_none());
        // return super.equals(o) && true;
        let conjunct = summary(&[0x2a, 0x2b, 0xb7, 0, 1, 0x99, 0, 5, 0x04, 0xac, 0x03, 0xac]);
        assert!(conjunct.requires_super);
        // return o == null || super.equals(o);
        let either = summary(&[0x2b, 0xc6, 0, 11, 0x2a, 0x2b, 0xb7, 0, 1, 0x99, 0, 5, 0x04, 0xac, 0x03, 0xac]);
        assert!(!either.requires_super);
        // if (this == o) return true; if (!super.equals(o)) return false; return true;
        let shortcut = summary(&[0x2a, 0x2b, 0xa6, 0, 5, 0x04, 0xac, 0x2a, 0x2b, 0xb7, 0, 1, 0x9a, 0, 5, 0x03, 0xac, 0x04, 0xac]);
        assert!(shortcut.requires_super);
        // if (o != null) return true; if (!super.equals(o)) return false; return true;
        let early = summary(&[0x2b, 0xc6, 0, 5, 0x04, 0xac, 0x2a, 0x2b, 0xb7, 0, 1, 0x9a, 0, 5, 0x03, 0xac, 0x04, 0xac]);
        assert!(!early.requires_super);
    }

    #[test]
    fn two_classes_compared_and_the_accessors_followed() {
        let classes = summary(&[0x2a, 0xb6, 0, 2, 0x2b, 0xb6, 0, 2, 0xa5, 0, 5, 0x03, 0xac, 0x04, 0xac]);
        assert!(classes.compares_class);
        let code = [0x2a, 0xb6, 0, 3, 0x2b, 0xb6, 0, 5, 0x60, 0xac];
        let inner = [0x2a, 0xb6, 0, 4, 0xac];
        let found = equals_summary(&code, &["p.C"], &pool, &|name| (name == "key").then_some(&inner[..])).expect("decodable");
        assert_eq!(found.accessors, ["key", "left"]);
    }

    #[test]
    fn switches_and_wide_instructions_have_their_length() {
        let table = [0x03, TABLESWITCH, 0, 0, 0, 0, 0, 20, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 20, 0, 0, 0, 20, 0xac];
        assert_eq!(decode(&table).map(|all| all.len()), Some(3));
        let lookup = [LOOKUPSWITCH, 0, 0, 0, 0, 0, 0, 20, 0, 0, 0, 1, 0, 0, 0, 7, 0, 0, 0, 20, 0xac];
        assert_eq!(decode(&lookup).map(|all| all.len()), Some(2));
        let wide = [WIDE, IINC, 0, 1, 0, 1, WIDE, ALOAD, 0, 1, 0xac];
        assert_eq!(decode(&wide).map(|all| all.len()), Some(3));
    }

    #[test]
    fn code_that_cannot_be_decoded_gives_nothing() {
        for code in [&[0xb7, 0][..], &[0xca], &[TABLESWITCH, 0, 0], &[LOOKUPSWITCH, 0, 0, 0, 0, 0, 0, 0, 255, 255, 255, 255], &[WIDE]] {
            assert!(equals_summary(code, &[], &pool, &|_| None).is_none(), "{code:?}");
        }
    }
}
