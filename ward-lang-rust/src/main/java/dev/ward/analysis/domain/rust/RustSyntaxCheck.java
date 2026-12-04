package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.rule.FlowView;
import dev.ward.analysis.domain.rule.RuleMatch;
import dev.ward.analysis.domain.rule.check.RuleCheck;
import java.util.List;
import java.util.stream.Stream;

/**
 * A check that decides from the syntax of one file alone, without types: it names the places to
 * report, and this class gives each the message of the rule.
 */
abstract class RustSyntaxCheck implements RuleCheck {
  private final String message;

  RustSyntaxCheck(final String message) {
    this.message = message;
  }

  /** The places to report in {@code root}; {@code unit} is null when the file is not known. */
  abstract List<Span> spans(SyntaxNode root, SourceUnit unit);

  @Override
  public final List<RuleMatch> matches(final SyntaxNode root) {
    return report(spans(root, null));
  }

  @Override
  public final List<RuleMatch> matches(
      final SyntaxNode root,
      final FlowView flow,
      final SourceUnit unit
  ) {
    return report(spans(root, unit));
  }

  private List<RuleMatch> report(final List<Span> spans) {
    return spans.stream().map(span -> new RuleMatch(span, message)).toList();
  }

  /** {@code node} and every node below it, in source order. */
  static Stream<SyntaxNode> walk(final SyntaxNode node) {
    return Stream.concat(Stream.of(node), node.children().stream().flatMap(RustSyntaxCheck::walk));
  }

  /** The children of {@code node} that are not comments. */
  static List<SyntaxNode> code(final SyntaxNode node) {
    return node.children().stream().filter(child -> !"comment".equals(child.kind())).toList();
  }
}
