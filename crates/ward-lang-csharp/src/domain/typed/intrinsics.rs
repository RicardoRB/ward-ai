//! `cross-platform-intrinsics-preferred`: a call of `Add`, `Subtract`, `And`, `Or`, `Xor` or
//! `Divide` on an x86 or Arm intrinsics class (`Sse`, `Sse2`, `Avx`, `Avx2`, `AdvSimd`) that the
//! operators of `Vector64<T>`, `Vector128<T>` and `Vector256<T>` replace in the same way, in a
//! project that targets .NET 7 or later, where those operators exist. The call must resolve to
//! the library method and give two vectors. `Multiply` is left out: the integer forms widen.

use super::project::NET_7;
use super::framework::targets_net;
use super::library::{FACT_KINDS, call_of, member_calls, type_of};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("cross-platform-intrinsics-preferred", (KINDS, &[FactKind::Type, FactKind::Call], find)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;
const CLASSES: [&str; 5] = [
    "System.Runtime.Intrinsics.X86.Sse",
    "System.Runtime.Intrinsics.X86.Sse2",
    "System.Runtime.Intrinsics.X86.Avx",
    "System.Runtime.Intrinsics.X86.Avx2",
    "System.Runtime.Intrinsics.Arm.AdvSimd",
];
const OPERATIONS: [&str; 6] = ["Add", "Subtract", "And", "Or", "Xor", "Divide"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    if !targets_net(types, NET_7) {
        return Vec::new();
    }
    member_calls(root)
        .into_iter()
        .filter(|c| OPERATIONS.contains(&c.name.as_str()) && c.args.len() == 2)
        .filter(|c| CLASSES.iter().any(|class| call_of(types, c.node, class).is_some()))
        .filter(|c| c.args.iter().all(|a| type_of(types, a).is_some_and(|t| t.name.starts_with("System.Runtime.Intrinsics.Vector") && t.array_depth == 0)))
        .map(|c| c.node.span)
        .collect()
}
