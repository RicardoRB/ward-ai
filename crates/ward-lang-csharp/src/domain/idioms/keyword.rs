//! `identifier-matches-keyword`: an externally visible type, or a virtual, abstract or interface
//! member of one, or a parameter of such a member, named like a reserved word of Visual Basic
//! (compared without regard to case). Namespaces and the keywords of C++/CLI are not checked.

use crate::domain::syntax::{child, children, name_text, text};
use crate::domain::typed::{Member, type_declarations};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use crate::domain::syntax::TreeScan;

/// The scans of this module, by rule name.
pub(super) const SCANS: &[(&str, TreeScan)] = &[
    ("identifier-matches-keyword", identifier_matches_keyword),
];

/// The reserved words of Visual Basic, in lower case.
const RESERVED: &[&str] = &[
    "addhandler", "addressof", "alias", "and", "andalso", "as", "boolean", "byref", "byte", "byval", "call", "case", "catch", "cbool", "cbyte", "cchar", "cdate", "cdbl", "cdec", "char", "cint", "class",
    "clng", "cobj", "const", "continue", "csbyte", "cshort", "csng", "cstr", "ctype", "cuint", "culng", "cushort", "date", "decimal", "declare", "default", "delegate", "dim", "directcast", "do", "double",
    "each", "else", "elseif", "end", "endif", "enum", "erase", "error", "event", "exit", "false", "finally", "for", "friend", "function", "get", "gettype", "getxmlnamespace", "global", "gosub", "goto",
    "handles", "if", "implements", "imports", "in", "inherits", "integer", "interface", "is", "isnot", "let", "lib", "like", "long", "loop", "me", "mod", "module", "mustinherit", "mustoverride",
    "mybase", "myclass", "namespace", "narrowing", "new", "next", "not", "nothing", "notinheritable", "notoverridable", "object", "of", "on", "operator", "option", "optional", "or", "orelse",
    "overloads", "overridable", "overrides", "paramarray", "partial", "private", "property", "protected", "public", "raiseevent", "readonly", "redim", "rem", "removehandler", "resume", "return",
    "sbyte", "select", "set", "shadows", "shared", "short", "single", "static", "step", "stop", "string", "structure", "sub", "synclock", "then", "throw", "to", "true", "try", "trycast", "typeof",
    "uinteger", "ulong", "ushort", "using", "variant", "wend", "when", "while", "widening", "with", "withevents", "writeonly", "xor",
];

fn is_reserved(name: &str) -> bool {
    RESERVED.contains(&name.to_lowercase().as_str())
}

#[must_use]
pub fn identifier_matches_keyword(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    for decl in type_declarations(root).iter().filter(|d| d.externally_visible) {
        if let Some(name) = child(decl.node, "identifier").filter(|n| is_reserved(&text(n))) {
            found.push(name.span);
        }
        let interface = decl.node.kind == "interface_declaration";
        for member in decl.members.iter().filter(|m| overridable(m, interface)) {
            member_names(member.body, &mut found);
        }
    }
    found
}

/// A member whose name a derived or implementing type has to repeat.
fn overridable(member: &Member<'_>, interface: bool) -> bool {
    let visible = interface || member.mods.contains("public") || member.mods.contains("protected");
    visible && !member.mods.contains("override") && (interface || member.mods.contains("virtual") || member.mods.contains("abstract"))
}

fn member_names(body: &SyntaxNode, found: &mut Vec<Span>) {
    if !matches!(body.kind.as_str(), "method_declaration" | "property_declaration" | "event_declaration") {
        return;
    }
    let Some(name) = child(body, "member_name").filter(|n| children(n, "identifier").count() == 1) else { return };
    if is_reserved(&name_text(name)) {
        found.push(name.span);
    }
    let parameters = child(body, "parameter_list").into_iter().flat_map(|list| children(list, "parameter"));
    found.extend(parameters.filter_map(|p| child(p, "identifier")).filter(|id| is_reserved(&text(id))).map(|id| id.span));
}
