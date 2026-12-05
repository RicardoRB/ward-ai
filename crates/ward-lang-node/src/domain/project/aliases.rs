//! The names of a file's export lists and default export that bind a local name under an export
//! name: `export { a, a as b }` and `export default a`. Re-exports from another module are not local
//! bindings and are skipped.

use super::tokens::{IDENTIFIER, Tokens, signed};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const EXPORT: &str = "export";
const DEFAULT: &str = "default";
const AS: &str = "as";
const FROM: &str = "from";
const OPEN: &str = "{";
const CLOSE: &str = "}";
const ALIASED_ITEM_TOKENS: isize = 3;

/// A local binding exported under a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportAlias {
    /// The local name.
    pub local: String,
    /// The export name, `default` for a default export.
    pub exported: String,
    /// Where the export name is written.
    pub span: Span,
}

/// The local bindings `tree` exports, in source order.
#[must_use]
pub fn export_aliases(tree: &SyntaxNode) -> Vec<ExportAlias> {
    let tokens = Tokens::of(tree);
    let mut aliases = Vec::new();
    let mut i = 0;
    while i < signed(tokens.len()) {
        if tokens.is_keyword(i, EXPORT) && tokens.is_punctuation(i + 1, OPEN) {
            i = export_list(&tokens, i + 1, &mut aliases);
        } else {
            add_default(&tokens, i, &mut aliases);
        }
        i += 1;
    }
    aliases
}

fn alias(tokens: &Tokens<'_>, local: isize, exported: isize) -> ExportAlias {
    ExportAlias {
        local: tokens.text(local).to_owned(),
        exported: tokens.text(exported).to_owned(),
        span: tokens.span(exported),
    }
}

fn add_default(tokens: &Tokens<'_>, i: isize, aliases: &mut Vec<ExportAlias>) {
    if tokens.is_keyword(i, EXPORT)
        && tokens.is_keyword(i + 1, DEFAULT)
        && i + 2 < signed(tokens.len())
        && tokens.kind(i + 2) == IDENTIFIER
    {
        aliases.push(ExportAlias {
            local: tokens.text(i + 2).to_owned(),
            exported: DEFAULT.to_owned(),
            span: tokens.span(i + 1),
        });
    }
}

/// Reads the items of the list opened at `open`; returns the index of its close brace.
fn export_list(tokens: &Tokens<'_>, open: isize, aliases: &mut Vec<ExportAlias>) -> isize {
    let size = signed(tokens.len());
    let mut items = Vec::new();
    let mut j = open + 1;
    while j < size && !tokens.is_punctuation(j, CLOSE) {
        if tokens.kind(j) == IDENTIFIER {
            let renamed = tokens.is_keyword(j + 1, AS) && j + 2 < size;
            items.push(alias(tokens, j, if renamed { j + 2 } else { j }));
            j += if renamed { ALIASED_ITEM_TOKENS } else { 1 };
        } else {
            j += 1;
        }
    }
    if !(j + 1 < size && tokens.is_keyword(j + 1, FROM)) {
        aliases.extend(items);
    }
    j
}
