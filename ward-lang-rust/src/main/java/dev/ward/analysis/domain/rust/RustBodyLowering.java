package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.ControlFlowBuilder;
import dev.ward.analysis.domain.ir.ControlFlowGraph;
import dev.ward.analysis.domain.ir.FlowEdgeKind;
import dev.ward.analysis.domain.ir.FlowSite;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.ir.VariableAccess;
import java.util.List;
import java.util.Set;

/**
 * Lowers the statements of one Rust body into a control-flow graph. A block, {@code if}, {@code
 * match}, loop, labeled block and the jumps are lowered when they are a statement, the tail of a
 * block, an arm, or the initializer of a {@code let}. One nested deeper in a statement, such as a
 * block passed as an argument, is lowered just before the step that holds it, and that step keeps
 * only its reads. A closure or an {@code async} block is part of the step that holds it. A nested
 * function or type is another body. The branches, loops, jumps and {@code let} statements are lowered by their own
 * classes, which share this body's builder. shortcut: the conditions of a let chain are one step
 * that does not short-circuit, and a guard that fails does not fall to the next arm; upgrade by
 * lowering each operand. shortcut: a block-like expression nested in a condition, a guard or a
 * {@code match} subject stays part of that step; upgrade when such a shape is reported.
 */
final class RustBodyLowering {
  private static final String MACRO_ITEM = "macroItem";
  private static final String LOOP = "loopExpression";
  private static final Set<String> STRUCTURED =
      Set.of(RustKinds.BLOCK, LOOP, "ifExpression", "matchExpression", "unsafeBlockExpression");
  private static final Set<String> OPAQUE =
      Set.of(RustKinds.BLOCK, "closureExpression", "asyncBlockExpression", "constBlockExpression");

  private final ControlFlowBuilder flow;
  private final RustAccesses accesses;
  private final RustFlowSites sites;
  private final RustLoopLowering loops;
  private final RustBranchLowering branches;
  private final RustJumpLowering jumps;
  private final RustLetLowering lets;

  /**
   * Starts the lowering of one body.
   *
   * @param accesses the finder of the variable accesses of the body
   * @param sites the finder of the calls of the body
   * @param neverFunctions the names of the functions of the file that return {@code !}
   */
  RustBodyLowering(
      final RustAccesses accesses,
      final RustFlowSites sites,
      final Set<String> neverFunctions
  ) {
    this.flow = new ControlFlowBuilder(accesses, sites);
    this.accesses = accesses;
    this.sites = sites;
    this.jumps = new RustJumpLowering(flow, neverFunctions);
    this.loops = new RustLoopLowering(flow, this::block);
    this.branches = new RustBranchLowering(flow, this::block, this::expression);
    this.lets = new RustLetLowering(flow, jumps, this::block, this::expression, this::nested);
  }

  /**
   * Lowers a body.
   *
   * @param name the name of the body
   * @param entry the parameter accesses, bound at the entry
   * @param parameterSites the sites of the parameters that a framework fills from the request
   * @param body the block of the body
   * @param span where the body is in the source
   * @return the graph of the body
   */
  ControlFlowGraph lower(
      final String name,
      final List<VariableAccess> entry,
      final List<FlowSite> parameterSites,
      final SyntaxNode body,
      final Span span
  ) {
    flow.record(entry, parameterSites);
    block(body);
    return flow.build(name, span);
  }

  /**
   * Lowers the body of a closure or an {@code async} block, which is a block or an expression.
   *
   * @param name the name of the body
   * @param entry the parameter accesses, bound at the entry
   * @param body the block or expression of the body
   * @param span where the body is in the source
   * @return the graph of the body
   */
  ControlFlowGraph lowerDeferred(
      final String name,
      final List<VariableAccess> entry,
      final SyntaxNode body,
      final Span span
  ) {
    flow.record(entry, List.of());
    if (RustKinds.BLOCK.equals(body.kind())) {
      block(body);
    } else {
      expression(body);
    }
    return flow.build(name, span);
  }

  private void block(final SyntaxNode block) {
    final SyntaxNode statements = RustTrees.child(block, RustKinds.STATEMENTS);
    if (statements == null) {
      return;
    }
    for (final SyntaxNode child : statements.children()) {
      if (RustKinds.STATEMENT.equals(child.kind())) {
        statement(child);
      } else {
        expression(child);
      }
    }
  }

  private void statement(final SyntaxNode statement) {
    final SyntaxNode inner = statement.children().get(0);
    switch (inner.kind()) {
      case "letStatement" -> lets.letStatement(inner);
      case "expressionStatement" -> expression(inner.children().get(0));
      case "macroInvocationSemi" -> jumps.macroStatement(inner, inner);
      case RustKinds.ITEM -> item(inner);
      default -> {
        // An empty statement.
      }
    }
  }

  private void item(final SyntaxNode item) {
    final SyntaxNode macro = RustTrees.child(item, MACRO_ITEM);
    if (macro != null && RustAttributes.configured(item)) {
      flow.add(item, false);
    } else if (macro != null) {
      jumps.macroStatement(item, RustTrees.child(macro, "macroInvocationSemi"));
    }
  }

  private void expression(final SyntaxNode node) {
    if (RustKinds.WITH_BLOCK.equals(node.kind())) {
      withBlock(node);
      return;
    }
    final List<SyntaxNode> parts = node.children();
    if (parts.size() == 1 && RustKinds.WITH_BLOCK.equals(parts.get(0).kind())) {
      withBlock(parts.get(0));
    } else if (parts.isEmpty()) {
      flow.add(node, false);
    } else {
      nested(node);
      jumps.jumpOrStep(node);
    }
  }

  /**
   * Lowers the block-like expressions nested in the step {@code node}, outermost first, before the
   * step itself.
   */
  private void nested(final SyntaxNode node) {
    for (final SyntaxNode child : node.children()) {
      if (structured(child)) {
        withBlock(child);
        accesses.lowered(child.span());
        sites.lowered(child.span());
      } else if (!OPAQUE.contains(child.kind())) {
        nested(child);
      }
    }
  }

  /** Whether {@code node} is a block-like expression that {@link #withBlock} lowers as flow. */
  private static boolean structured(final SyntaxNode node) {
    if (!RustKinds.WITH_BLOCK.equals(node.kind())) {
      return false;
    }
    final SyntaxNode last = node.children().get(node.children().size() - 1);
    return STRUCTURED.contains(last.kind()) || structured(last);
  }

  private void withBlock(final SyntaxNode node) {
    final List<SyntaxNode> parts = node.children();
    final SyntaxNode last = parts.get(parts.size() - 1);
    switch (last.kind()) {
      case RustKinds.BLOCK -> branches.labeledOrPlain(node, last);
      case LOOP -> loops.loop(last);
      case "ifExpression" -> branches.ifExpression(last);
      case "matchExpression" -> branches.matchExpression(last);
      case "unsafeBlockExpression" -> block(RustTrees.child(last, RustKinds.BLOCK));
      case RustKinds.WITH_BLOCK -> withConfiguration(node, last);
      default -> flow.add(node, false);
    }
  }

  /**
   * Lowers a block-like expression, which may be under a {@code #[cfg(..)]} attribute: another
   * configuration compiles that one out, so the flow also goes around it and a jump inside it ends
   * no later code.
   */
  private void withConfiguration(final SyntaxNode attributed, final SyntaxNode inner) {
    if (!RustAttributes.configured(attributed)) {
      withBlock(inner);
      return;
    }
    final int body = flow.newBlock();
    final int after = flow.newBlock();
    flow.edge(flow.current(), body, FlowEdgeKind.NORMAL);
    flow.edge(flow.current(), after, FlowEdgeKind.NORMAL);
    flow.moveTo(body);
    withBlock(inner);
    flow.edge(flow.current(), after, FlowEdgeKind.NORMAL);
    flow.moveTo(after);
  }
}
