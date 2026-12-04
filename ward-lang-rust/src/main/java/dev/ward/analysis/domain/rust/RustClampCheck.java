package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Reports {@code x.max(lo).min(hi)} and {@code x.min(hi).max(lo)} where {@code lo} and {@code hi}
 * are numeric literals with {@code lo <= hi}: {@code x.clamp(lo, hi)} says it, and cannot give a
 * different answer for those bounds. Bounds that are not literals, or are in the wrong order (where
 * {@code clamp} would panic), are left alone, as is a chain that continues a longer one.
 */
public final class RustClampCheck extends RustSyntaxCheck {
  private static final String NUMBER = "-?\\d[\\d_]*(?:\\.\\d[\\d_]*)?(?:[iuf](?:8|16|32|64|128|size))?";
  private static final Pattern CHAIN =
      Pattern.compile("^(.+)\\.(max|min)\\((" + NUMBER + ")\\)\\.(max|min)\\((" + NUMBER + ")\\)$");
  private static final Pattern CHAINED =
      Pattern.compile("\\.(?:max|min)\\(" + NUMBER + "\\)$");
  private static final Pattern SUFFIX = Pattern.compile("[iuf](?:8|16|32|64|128|size)$");
  private static final int FIRST_CALL = 2;
  private static final int FIRST_BOUND = 3;
  private static final int SECOND_CALL = 4;
  private static final int SECOND_BOUND = 5;
  private static final String MAX = "max";

  /** Creates the check with the message of each finding. */
  public RustClampCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root)
        .filter(node -> RustKinds.EXPRESSION.equals(node.kind()))
        .filter(node -> clamps(RustTrees.text(node)))
        .map(SyntaxNode::span)
        .toList();
  }

  private static boolean clamps(final String text) {
    final Matcher chain = CHAIN.matcher(text);
    if (!chain.matches() || CHAINED.matcher(chain.group(1)).find()) {
      return false;
    }
    final String first = chain.group(FIRST_CALL);
    if (first.equals(chain.group(SECOND_CALL))) {
      return false;
    }
    final double firstBound = value(chain.group(FIRST_BOUND));
    final double secondBound = value(chain.group(SECOND_BOUND));
    final double low = MAX.equals(first) ? firstBound : secondBound;
    final double high = MAX.equals(first) ? secondBound : firstBound;
    return low <= high;
  }

  private static double value(final String literal) {
    final String digits = SUFFIX.matcher(literal.replace("_", "")).replaceFirst("");
    return Double.parseDouble(digits);
  }
}
