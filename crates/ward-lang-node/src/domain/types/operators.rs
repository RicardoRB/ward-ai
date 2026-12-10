//! The type of a binary operator over the types of its operands, as 0.12.x `Operators` gives it.

use super::literals::{BOOLEAN, NUMBER, STRING, widen};
use super::members::is_nullish;
use super::model::TsType;

const BIGINT: &str = "bigint";

/// The type of `left operator right`.
pub fn binary(operator: &str, left: TsType, right: TsType) -> TsType {
    match operator {
        "+" => plus(&left, &right),
        "-" | "*" | "/" | "%" | "**" | "<<" | "&" | "|" | "^" => arithmetic(left, &right),
        "==" | "!=" | "===" | "!==" | "<" | ">" | "<=" | ">=" | "instanceof" | "in" => TsType::named(BOOLEAN),
        "??" => {
            if left.is_known() { join(non_null(left), right) } else { TsType::Unknown }
        }
        "||" => {
            if !left.is_known() {
                return TsType::Unknown;
            }
            let kept = match left {
                TsType::Union(parts) => without(parts, true),
                other => other,
            };
            join(kept, right)
        }
        "&&" => {
            if left.is_known() && right.is_known() && left.print() == right.print() { left } else { TsType::Unknown }
        }
        _ => TsType::Unknown,
    }
}

/// The type of a value that is either `first` or `second`: one when the other is the same or its
/// literal, a union otherwise.
pub fn join(first: TsType, second: TsType) -> TsType {
    if !first.is_known() || !second.is_known() {
        return TsType::Unknown;
    }
    if first.print() == second.print() || widens(&second, &first) {
        return first;
    }
    if widens(&first, &second) { second } else { TsType::Union(vec![first, second]) }
}

fn widens(literal: &TsType, wide: &TsType) -> bool {
    widen(literal.clone()).print() == wide.print()
}

/// `ty` without `null` and `undefined`.
pub fn non_null(ty: TsType) -> TsType {
    match ty {
        TsType::Union(parts) => without(parts, false),
        other => other,
    }
}

fn without(parts: Vec<TsType>, falsy: bool) -> TsType {
    let mut kept: Vec<TsType> = parts.into_iter().filter(|part| !is_nullish(part) && !(falsy && part.print() == "false")).collect();
    if kept.len() == 1 { kept.remove(0) } else { TsType::Union(kept) }
}

fn plus(left: &TsType, right: &TsType) -> TsType {
    let l = widen(left.clone()).print();
    let r = widen(right.clone()).print();
    if l == STRING || r == STRING {
        return TsType::named(STRING);
    }
    if !left.is_known() || !right.is_known() {
        return TsType::Unknown;
    }
    if l == NUMBER && r == NUMBER {
        return TsType::named(NUMBER);
    }
    if l == BIGINT && r == BIGINT { left.clone() } else { TsType::Unknown }
}

fn arithmetic(left: TsType, right: &TsType) -> TsType {
    if left.print() == BIGINT && right.print() == BIGINT { left } else { TsType::named(NUMBER) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_primitive_and_its_literal_join_as_the_primitive() {
        assert_eq!(join(TsType::named("number"), TsType::named("1")).print(), "number");
        assert_eq!(join(TsType::named("\"a\""), TsType::named("string")).print(), "string");
        assert_eq!(join(TsType::named("number"), TsType::named("string")).print(), "number | string");
        assert_eq!(binary("+", TsType::named("1"), TsType::named("number")).print(), "number");
        assert_eq!(binary("||", TsType::Union(vec![TsType::named("string"), TsType::named("undefined")]), TsType::named("\"x\"")).print(), "string");
    }
}
