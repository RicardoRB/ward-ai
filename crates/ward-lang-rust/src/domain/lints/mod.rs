//! Rust checks that the shape language cannot state: they compare a name or a line with other parts of the same
//! file. Each one is a function of the syntax tree that lists the places to report.
mod arms;
mod bindings;
mod branches;
mod derives;
mod doc_lists;
mod doc_sections;
mod docs;
mod format_args;
mod generics;
mod impls;
mod labels;
mod masks;
mod modules;
mod names;
mod numbers;
mod operands;
mod ranges;
mod recursion;
mod redundant_comparisons;
mod spacing;
mod structs;
mod unsafe_blocks;

use ward_analysis_api::domain::ir::{Certainty, SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// A place a scan reports, and how sure the scan is of it.
pub(crate) struct Found {
    span: Span,
    certainty: Certainty,
}

impl Found {
    pub(crate) const fn sure(span: Span) -> Self {
        Self { span, certainty: Certainty::High }
    }

    pub(crate) const fn unsure(span: Span) -> Self {
        Self { span, certainty: Certainty::Low }
    }
}

/// A check made of one message and one scan of the tree.
struct Scan {
    message: String,
    scan: fn(&SyntaxNode) -> Vec<Found>,
}

impl RuleCheck for Scan {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        (self.scan)(root)
            .into_iter()
            .map(|found| RuleMatch::at(found.span, self.message.clone()).with_certainty(found.certainty))
            .collect()
    }
}

fn boxed(message: String, scan: fn(&SyntaxNode) -> Vec<Found>) -> Box<dyn RuleCheck> {
    Box::new(Scan { message, scan })
}

/// A `mod name;` that loads the file of an earlier one through the same path attribute.
pub fn duplicate_mod(message: String) -> Box<dyn RuleCheck> {
    boxed(message, modules::duplicate_mod)
}

/// A pattern of three or more integer literals that make one run of consecutive values.
pub fn manual_range_patterns(message: String) -> Box<dyn RuleCheck> {
    boxed(message, ranges::manual_range_patterns)
}

/// A range of two integer literals whose start is greater than its end.
pub fn reversed_empty_ranges(message: String) -> Box<dyn RuleCheck> {
    boxed(message, ranges::reversed_empty)
}

/// A label that no `break` or `continue` below its loop or block names.
pub fn unused_labels(message: String) -> Box<dyn RuleCheck> {
    boxed(message, labels::unused)
}

/// A lifetime parameter of a function that nothing in the function names.
pub fn unused_lifetimes(message: String) -> Box<dyn RuleCheck> {
    boxed(message, generics::unused_lifetimes)
}

/// A lifetime parameter of a function or impl that is named once besides its declaration.
pub fn single_use_lifetimes(message: String) -> Box<dyn RuleCheck> {
    boxed(message, generics::single_use_lifetimes)
}

/// A type parameter of a free or inherent function that nothing in the function names.
pub fn unused_type_parameters(message: String) -> Box<dyn RuleCheck> {
    boxed(message, generics::unused_type_parameters)
}

/// A function parameter `_a` next to a parameter `a`.
pub fn duplicate_underscore_argument(message: String) -> Box<dyn RuleCheck> {
    boxed(message, generics::duplicate_underscore_argument)
}

/// A function whose first reachable statement calls the function itself.
pub fn unconditional_recursion(message: String) -> Box<dyn RuleCheck> {
    boxed(message, recursion::scan)
}

/// An `unsafe` block without a `SAFETY:` comment above it.
pub fn undocumented_unsafe_blocks(message: String) -> Box<dyn RuleCheck> {
    boxed(message, unsafe_blocks::scan)
}

/// An inherent `impl` of a type that an earlier `impl` block of the same scope already names.
pub fn multiple_inherent_impl(message: String) -> Box<dyn RuleCheck> {
    boxed(message, impls::multiple_inherent)
}

/// A doc comment before a statement, a tail expression or a match arm.
pub fn unused_doc_comments(message: String) -> Box<dyn RuleCheck> {
    boxed(message, docs::unused)
}

/// A format macro whose named argument is taken by a placeholder without a name.
pub fn named_arguments_used_positionally(message: String) -> Box<dyn RuleCheck> {
    boxed(message, format_args::named_arguments_used_positionally)
}

/// A private item whose name no other part of the file spells.
pub fn dead_code(message: String) -> Box<dyn RuleCheck> {
    boxed(message, names::dead_code)
}

/// An import whose name no other part of the file spells.
pub fn unused_imports(message: String) -> Box<dyn RuleCheck> {
    boxed(message, names::unused_imports)
}

/// A function that binds more than four distinct one-letter names.
pub fn many_single_char_names(message: String) -> Box<dyn RuleCheck> {
    boxed(message, bindings::many_single_char_names)
}

/// A type that derives `Hash` next to a hand-written `PartialEq` impl.
pub fn derived_hash_with_manual_eq(message: String) -> Box<dyn RuleCheck> {
    boxed(message, derives::derived_hash_with_manual_eq)
}

/// A type that derives one of `Ord` and `PartialOrd` and writes the other by hand.
pub fn derive_ord_xor_partial_ord(message: String) -> Box<dyn RuleCheck> {
    boxed(message, derives::derive_ord_xor_partial_ord)
}

/// A hand-written `Clone` impl for a type that is `Copy`.
pub fn expl_impl_clone_on_copy(message: String) -> Box<dyn RuleCheck> {
    boxed(message, derives::expl_impl_clone_on_copy)
}

/// A `Clone` impl of a `Copy` type whose `clone` is not `*self`.
pub fn non_canonical_clone_impl(message: String) -> Box<dyn RuleCheck> {
    boxed(message, derives::non_canonical_clone_impl)
}

/// A `PartialOrd` impl of an `Ord` type whose `partial_cmp` is not `Some(self.cmp(other))`.
pub fn non_canonical_partial_ord_impl(message: String) -> Box<dyn RuleCheck> {
    boxed(message, derives::non_canonical_partial_ord_impl)
}

/// A public `new` without parameters on a type that has no `Default`.
pub fn new_without_default(message: String) -> Box<dyn RuleCheck> {
    boxed(message, derives::new_without_default)
}

/// A public constructor named like its type.
pub fn self_named_constructors(message: String) -> Box<dyn RuleCheck> {
    boxed(message, derives::self_named_constructors)
}

/// A public unsafe function whose docs lack a `# Safety` section.
pub fn missing_safety_doc(message: String) -> Box<dyn RuleCheck> {
    boxed(message, doc_sections::missing_safety_doc)
}

/// A public function that returns a `Result` and whose docs lack an `# Errors` section.
pub fn missing_errors_doc(message: String) -> Box<dyn RuleCheck> {
    boxed(message, doc_sections::missing_errors_doc)
}

/// A public function that can panic and whose docs lack a `# Panics` section.
pub fn missing_panics_doc(message: String) -> Box<dyn RuleCheck> {
    boxed(message, doc_sections::missing_panics_doc)
}

/// A `# Safety` section on a public function that is not unsafe.
pub fn unnecessary_safety_doc(message: String) -> Box<dyn RuleCheck> {
    boxed(message, doc_sections::unnecessary_safety_doc)
}

/// A doc comment separated from its item by an empty line.
pub fn empty_line_after_doc_comments(message: String) -> Box<dyn RuleCheck> {
    boxed(message, doc_sections::empty_line_after_doc_comments)
}

/// An outer attribute separated from its item by an empty line.
pub fn empty_line_after_outer_attr(message: String) -> Box<dyn RuleCheck> {
    boxed(message, doc_sections::empty_line_after_outer_attr)
}

/// A run of doc comment lines that holds no text.
pub fn empty_docs(message: String) -> Box<dyn RuleCheck> {
    boxed(message, doc_sections::empty_docs)
}

/// A function whose only generic parameter is a lifetime that the elision rules would supply.
pub fn needless_lifetimes(message: String) -> Box<dyn RuleCheck> {
    boxed(message, generics::needless_lifetimes)
}

/// A `Copy` type that implements `Iterator`.
pub fn copy_iterator(message: String) -> Box<dyn RuleCheck> {
    boxed(message, derives::copy_iterator)
}

/// A type that derives `Deserialize` and has an unsafe method or block in an impl.
pub fn unsafe_derive_deserialize(message: String) -> Box<dyn RuleCheck> {
    boxed(message, derives::unsafe_derive_deserialize)
}

/// A struct literal of bare field names in another order than the definition.
pub fn inconsistent_struct_constructor(message: String) -> Box<dyn RuleCheck> {
    boxed(message, structs::inconsistent_struct_constructor)
}

/// `Name::default()` for a unit struct that derives `Default`.
pub fn default_constructed_unit_structs(message: String) -> Box<dyn RuleCheck> {
    boxed(message, structs::default_constructed_unit_structs)
}

/// An `unsafe impl Send` for a struct that holds a field that is not `Send`.
pub fn non_send_fields_in_send_ty(message: String) -> Box<dyn RuleCheck> {
    boxed(message, structs::non_send_fields_in_send_ty)
}

/// A getter that returns another field than the one its name says.
pub fn misnamed_getters(message: String) -> Box<dyn RuleCheck> {
    boxed(message, structs::misnamed_getters)
}

/// A struct whose field names repeat a word or the struct name.
pub fn struct_field_names(message: String) -> Box<dyn RuleCheck> {
    boxed(message, structs::struct_field_names)
}

/// An enum whose variant names repeat a word or the enum name.
pub fn enum_variant_names(message: String) -> Box<dyn RuleCheck> {
    boxed(message, structs::enum_variant_names)
}

/// A public item named after the inline module it sits in.
pub fn module_name_repetitions(message: String) -> Box<dyn RuleCheck> {
    boxed(message, structs::module_name_repetitions)
}

/// A `match` arm whose body is the body of an earlier arm.
pub fn match_same_arms(message: String) -> Box<dyn RuleCheck> {
    boxed(message, arms::match_same_arms)
}

/// A `max` and a `min` with integer literals that leave only the outer bound.
pub fn min_max(message: String) -> Box<dyn RuleCheck> {
    boxed(message, numbers::min_max)
}

/// A `new` constructor that does not return `Self`.
pub fn new_ret_no_self(message: String) -> Box<dyn RuleCheck> {
    boxed(message, derives::new_ret_no_self)
}

/// A public method that returns a changed `Self` and is not marked `must_use`.
pub fn return_self_not_must_use(message: String) -> Box<dyn RuleCheck> {
    boxed(message, derives::return_self_not_must_use)
}

/// A doc comment whose long first paragraph is followed by more paragraphs.
pub fn too_long_first_doc_paragraph(message: String) -> Box<dyn RuleCheck> {
    boxed(message, doc_sections::too_long_first_doc_paragraph)
}

/// A doc comment with a paragraph of text that does not end like a sentence.
pub fn doc_paragraphs_missing_punctuation(message: String) -> Box<dyn RuleCheck> {
    boxed(message, doc_sections::doc_paragraphs_missing_punctuation)
}

/// A comparison of a masked or or-ed value with a literal that the mask settles.
pub fn bad_bit_mask(message: String) -> Box<dyn RuleCheck> {
    boxed(message, masks::bad_bit_mask)
}

/// A comparison of an or-ed value with a bound that the or-ed bits never move.
pub fn ineffective_bit_mask(message: String) -> Box<dyn RuleCheck> {
    boxed(message, masks::ineffective_bit_mask)
}

/// A chain of `&&` or `||` with two bounds on one operand, of which one decides the other.
pub fn redundant_comparisons(message: String) -> Box<dyn RuleCheck> {
    boxed(message, redundant_comparisons::redundant_comparisons)
}

/// An `if` and its `else` that begin or end with the same call statement.
pub fn branches_sharing_code(message: String) -> Box<dyn RuleCheck> {
    boxed(message, branches::branches_sharing_code)
}

/// A `match` arm of literals or ranges that covers a value an earlier arm covers.
pub fn match_overlapping_arm(message: String) -> Box<dyn RuleCheck> {
    boxed(message, arms::match_overlapping_arm)
}

/// An `if` statement followed on the same line by another `if`.
pub fn possible_missing_else(message: String) -> Box<dyn RuleCheck> {
    boxed(message, spacing::possible_missing_else)
}

/// An `else` parted by a line break from the `if` after it.
pub fn suspicious_else_formatting(message: String) -> Box<dyn RuleCheck> {
    boxed(message, spacing::suspicious_else_formatting)
}

/// An assignment written like `a =- b`.
pub fn suspicious_assignment_formatting(message: String) -> Box<dyn RuleCheck> {
    boxed(message, spacing::suspicious_assignment_formatting)
}

/// A binary operator written against a spaced unary one.
pub fn suspicious_unary_op_formatting(message: String) -> Box<dyn RuleCheck> {
    boxed(message, spacing::suspicious_unary_op_formatting)
}

/// A `SAFETY:` comment above code that holds nothing unsafe.
pub fn unnecessary_safety_comment(message: String) -> Box<dyn RuleCheck> {
    boxed(message, unsafe_blocks::unnecessary_safety_comment)
}

/// A doc line that continues a list item with less indentation than the item text.
pub fn doc_lazy_continuation(message: String) -> Box<dyn RuleCheck> {
    boxed(message, doc_lists::doc_lazy_continuation)
}

/// A doc line that continues a list item with more indentation than the item text.
pub fn doc_overindented_list_items(message: String) -> Box<dyn RuleCheck> {
    boxed(message, doc_lists::doc_overindented_list_items)
}
