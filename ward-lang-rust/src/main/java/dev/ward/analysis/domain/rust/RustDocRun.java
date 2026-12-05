package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.List;

/** The documentation comments of one node's children, grouped into the blocks they form. */
final class RustDocRun {
  private static final String TEXT = "text";

  private final List<RustDocBlocks.Block> blocks;
  private final List<SyntaxNode> run = new ArrayList<>();
  private boolean inner;
  private boolean marked;

  RustDocRun(final List<RustDocBlocks.Block> blocks) {
    this.blocks = blocks;
  }

  /** An outer attribute: it may hide the item that the comments above it document. */
  void attribute(final SyntaxNode child) {
    marked |= RustDocBlocks.HIDDEN.equals(RustDocBlocks.text(child));
  }

  /** A comment: it joins the run when it is documentation, and ends a run of the other style. */
  void comment(final SyntaxNode child) {
    final Boolean style = RustDocBlocks.docStyle(child.fields().getOrDefault(TEXT, ""));
    if (style == null) {
      return;
    }
    if (!run.isEmpty() && inner != style) {
      flush(false);
    }
    inner = style;
    run.add(child);
  }

  /** Any other child: it ends the run, and its own children are read in turn. */
  void other(final SyntaxNode child) {
    if (!run.isEmpty()) {
      flush(marked || RustDocBlocks.hidden(child));
    }
    marked = false;
    RustDocBlocks.collect(child, blocks);
  }

  /** The end of the children: a run that is still open is a block. */
  void finish() {
    if (!run.isEmpty()) {
      flush(false);
    }
  }

  private void flush(final boolean hidden) {
    blocks.add(RustDocBlocks.block(run, inner, hidden));
    run.clear();
  }
}
