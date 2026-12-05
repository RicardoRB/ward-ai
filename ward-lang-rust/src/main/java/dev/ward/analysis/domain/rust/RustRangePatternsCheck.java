package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Reports an or-pattern of at least three decimal integer literals that follow one another
 * ({@code 1 | 2 | 3}), in a pattern or in the pattern of {@code matches!}: the range pattern
 * {@code 1..=3} matches the same values. A list with a gap, or with a suffix, is left alone.
 */
public final class RustRangePatternsCheck extends RustSyntaxCheck {
  private static final Pattern ALTERNATIVES = Pattern.compile("^\\d{1,18}(?:\\|\\d{1,18}){2,}$");
  private static final Pattern MATCHES =
      Pattern.compile("^matches!\\([^,]*,(\\d{1,18}(?:\\|\\d{1,18}){2,})\\)$");
  private static final String PATTERN = "pattern";
  private static final String MACRO = "macroInvocation";

  /** Creates the check with the message of each finding. */
  public RustRangePatternsCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root)
        .filter(node -> PATTERN.equals(node.kind()) || MACRO.equals(node.kind()))
        .filter(node -> consecutive(alternatives(node)))
        .map(SyntaxNode::span)
        .toList();
  }

  private static String alternatives(final SyntaxNode node) {
    final String text = RustTrees.text(node);
    if (PATTERN.equals(node.kind())) {
      return ALTERNATIVES.matcher(text).matches() ? text : "";
    }
    final Matcher matches = MATCHES.matcher(text);
    return matches.matches() ? matches.group(1) : "";
  }

  private static boolean consecutive(final String alternatives) {
    if (alternatives.isEmpty()) {
      return false;
    }
    final String[] values = alternatives.split("\\|");
    for (int index = 1; index < values.length; index++) {
      if (Long.parseLong(values[index]) != Long.parseLong(values[index - 1]) + 1) {
        return false;
      }
    }
    return true;
  }
}
