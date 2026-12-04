package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.rule.FactNeed;
import dev.ward.analysis.domain.rule.FlowView;
import dev.ward.analysis.domain.rule.RuleMatch;
import dev.ward.analysis.domain.rule.ScopeView;
import dev.ward.analysis.domain.rule.check.RuleCheck;
import dev.ward.analysis.domain.types.CallTarget;
import dev.ward.analysis.domain.types.FactKind;
import dev.ward.analysis.domain.types.TypeRef;
import dev.ward.analysis.domain.types.UnitTypeFacts;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Optional;
import java.util.Set;

/**
 * The base of a Rust rule whose decision rests on the type of an expression (capability {@code
 * TYPES}). A rule extends it and implements {@link #inspect(SyntaxNode, Facts)}, which sees every
 * node of the file and returns the span to report, or null. {@link Facts#type(SyntaxNode)} answers
 * the type of an {@code expression} node as {@link RustTypeFacts} computed it, and is empty when
 * the source does not state it: a rule must then report nothing. Without any facts the check
 * reports nothing at all.
 */
public abstract class RustTypesCheck implements RuleCheck {
  private final String message;

  /** Creates the check with the message of each finding. */
  protected RustTypesCheck(final String message) {
    this.message = message;
  }

  /** What a rule may ask about the types of the file. */
  public static final class Facts {
    private final UnitTypeFacts unit;

    Facts(final UnitTypeFacts unit) {
      this.unit = unit;
    }

    /** The type of the expression {@code node}, or empty when it is unknown. */
    public Optional<TypeRef> type(final SyntaxNode node) {
      return unit.typeOf(node.span());
    }

    /** The type of the expression with its references removed, or empty when it is unknown. */
    public Optional<TypeRef> peeled(final SyntaxNode node) {
      return type(node).map(RustTypes::peel);
    }

    /** The call that the expression {@code node} makes, when its receiver or path is known. */
    public Optional<CallTarget> call(final SyntaxNode node) {
      return unit.callTarget(node.span());
    }
  }

  /** The span to report for {@code node}, or null when it is not reported. */
  protected abstract Span inspect(SyntaxNode node, Facts facts);

  @Override
  public final List<RuleMatch> matches(final SyntaxNode root) {
    return List.of();
  }

  @Override
  public final FactNeed needs() {
    return new FactNeed(Set.of(RustKinds.EXPRESSION), Set.of(FactKind.TYPE, FactKind.CALL));
  }

  @Override
  public final List<RuleMatch> matches(
      final SyntaxNode root,
      final FlowView flow,
      final ScopeView scopes,
      final UnitTypeFacts types,
      final SourceUnit unit
  ) {
    final List<RuleMatch> found = new ArrayList<>();
    visit(root, new Facts(types), new HashSet<>(), found);
    return List.copyOf(found);
  }

  private void visit(
      final SyntaxNode node,
      final Facts facts,
      final Set<Span> seen,
      final List<RuleMatch> found
  ) {
    final Span span = inspect(node, facts);
    if (span != null && seen.add(span)) {
      found.add(new RuleMatch(span, message));
    }
    node.children().forEach(child -> visit(child, facts, seen, found));
  }
}
