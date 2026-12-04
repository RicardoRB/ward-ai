package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.Optional;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Reports {@code if s.starts_with("ab") { .. s[2..] .. }} and {@code if s.ends_with("ab") { ..
 * s[..s.len() - 2] .. }} where the literal has the length that the slice cuts off: {@code
 * strip_prefix} or {@code strip_suffix} checks and cuts in one step. The literal is a string or a
 * character of plain ASCII text, which also proves that {@code s} is a string.
 */
public final class RustStripCheck extends RustSyntaxCheck {
  private static final Pattern CONDITION =
      Pattern.compile("^(\\w+(?:\\.\\w+)*)\\.(starts_with|ends_with)\\(\"([ !#-\\[\\]-~]*)\"\\)$");
  private static final Pattern CHARACTER_CONDITION =
      Pattern.compile("^(\\w+(?:\\.\\w+)*)\\.(starts_with|ends_with)\\('([ -&(-\\[\\]-~])'\\)$");
  private static final String STARTS_WITH = "starts_with";
  private static final String INDEX_OPEN = "[";

  /** Creates the check with the message of each finding. */
  public RustStripCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root)
        .filter(node -> "ifExpression".equals(node.kind()))
        .map(RustStripCheck::slice)
        .flatMap(Optional::stream)
        .toList();
  }

  private static Optional<Span> slice(final SyntaxNode branch) {
    final SyntaxNode condition = RustTrees.child(branch, RustKinds.EXPRESSION);
    final SyntaxNode body = RustTrees.child(branch, RustKinds.BLOCK);
    if (condition == null || body == null) {
      return Optional.empty();
    }
    final String text = RustTrees.text(condition);
    Matcher test = CONDITION.matcher(text);
    if (!test.matches()) {
      test = CHARACTER_CONDITION.matcher(text);
      if (!test.matches()) {
        return Optional.empty();
      }
    }
    final int length = test.group(3).getBytes(StandardCharsets.UTF_8).length;
    final String name = test.group(1);
    final String cut = STARTS_WITH.equals(test.group(2))
        ? name + INDEX_OPEN + length + "..]"
        : name + "[.." + name + ".len()-" + length + "]";
    return walk(body)
        .filter(node -> RustKinds.EXPRESSION.equals(node.kind()))
        .filter(node -> RustTrees.text(node).equals(cut))
        .findFirst()
        .map(SyntaxNode::span);
  }
}
