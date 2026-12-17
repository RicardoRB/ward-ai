//! An `asm!` block with the `nomem` option that is given a pointer or a reference (#1278). The Rust
//! reference defines `nomem` as the block reading and writing no memory outside itself, so an
//! address handed to it is an operand it has no business with.
use ra_ap_hir::Semantics;
use ra_ap_ide_db::RootDatabase;
use ra_ap_syntax::{AstNode, SyntaxNode, ast};

/// The note a macro call carries when its `asm!` block declares `nomem` and holds a pointer operand.
pub(super) const NOTE: &str = "asm:nomem-pointer";

/// Whether the expansion of a macro call holds an `asm!` block that declares `nomem` and takes an
/// operand of a raw pointer or reference type.
pub(super) fn nomem_with_pointer(sema: &Semantics<'_, RootDatabase>, expansion: &SyntaxNode) -> bool {
    expansion.descendants().filter_map(ast::AsmExpr::cast).any(|block| declares_nomem(&block) && block.asm_pieces().any(|piece| pointer_operand(sema, &piece)))
}

fn declares_nomem(block: &ast::AsmExpr) -> bool {
    block.asm_pieces().any(|piece| matches!(piece, ast::AsmPiece::AsmOptions(options) if options.asm_options().any(|option| option.nomem_token().is_some())))
}

fn pointer_operand(sema: &Semantics<'_, RootDatabase>, piece: &ast::AsmPiece) -> bool {
    let ast::AsmPiece::AsmOperandNamed(named) = piece else { return false };
    let Some(ast::AsmOperand::AsmRegOperand(operand)) = named.asm_operand() else { return false };
    let Some(values) = operand.asm_operand_expr() else { return false };
    [values.in_expr(), values.out_expr()].into_iter().flatten().any(|value| {
        sema.type_of_expr(&value).is_some_and(|info| info.original.as_raw_ptr().is_some() || info.original.as_reference().is_some())
    })
}
