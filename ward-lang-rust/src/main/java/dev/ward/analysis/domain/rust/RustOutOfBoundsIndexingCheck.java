package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.rule.RuleMatch;
import dev.ward.analysis.domain.rule.check.RuleCheck;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Reports an index or a range, written as a number, that lies outside an array whose length the
 * same function states, as Clippy's {@code out_of_bounds_indexing} does. The length comes from the
 * array type of a parameter or {@code let} ({@code [T; 3]}) or from an array literal ({@code [a,
 * b, c]} or {@code [x; 3]}) that initializes a {@code let}. A name that the function binds more
 * than once, an index that is not a number, and an array whose length is a constant are left alone.
 */
public final class RustOutOfBoundsIndexingCheck implements RuleCheck {
  private static final int MAX_DIGITS = 9;
  private static final String LET = "letStatement";
  private static final String PARAM = "functionParamPattern";
  private static final Pattern LENGTH = Pattern.compile("^(\\d[\\d_]*)(?:usize)?$");
  private static final String NUMBER = "(\\d[\\d_]*)(?:usize)?";
  private static final Pattern INDEX =
      Pattern.compile("^([A-Za-z_]\\w*)\\[" + NUMBER + "]$");
  private static final Pattern RANGE =
      Pattern.compile("^([A-Za-z_]\\w*)\\[(?:" + NUMBER + ")?\\.\\.(=)?(?:" + NUMBER + ")?]$");

  private final String message;

  /** Creates the check with the message of each finding. */
  public RustOutOfBoundsIndexingCheck(final String message) {
    this.message = message;
  }

  @Override
  public List<RuleMatch> matches(final SyntaxNode root) {
    final List<RuleMatch> found = new ArrayList<>();
    functions(root, found);
    return found;
  }

  private void functions(final SyntaxNode node, final List<RuleMatch> found) {
    if (RustKinds.FUNCTION.equals(node.kind())) {
      final Facts facts = new Facts();
      facts.read(node);
      facts.reports(node, message, found);
    }
    node.children().forEach(child -> functions(child, found));
  }

  /** What one function states about its arrays: lengths, and how often each name is bound. */
  private static final class Facts {
    private final Map<String, Long> lengths = new HashMap<>();
    private final Map<String, Integer> bindings = new HashMap<>();

    void read(final SyntaxNode node) {
      node.children().forEach(this::visit);
    }

    private void visit(final SyntaxNode node) {
      if (RustKinds.FUNCTION.equals(node.kind())) {
        return;
      }
      if (RustKinds.IDENTIFIER_PATTERN.equals(node.kind())) {
        bindings.merge(patternName(node), 1, Integer::sum);
      } else if (LET.equals(node.kind())) {
        record(RustTrees.child(node, RustKinds.PATTERN_NO_ALT), letLength(node));
      } else if (PARAM.equals(node.kind())) {
        record(
            RustTrees.child(node, RustKinds.PATTERN),
            typeLength(RustTypeNames.declaredText(node))
        );
      }
      node.children().forEach(this::visit);
    }

    private static String patternName(final SyntaxNode pattern) {
      final SyntaxNode name = RustTrees.find(pattern, RustKinds.IDENTIFIER);
      return name == null ? "" : RustTrees.name(name);
    }

    private void record(final SyntaxNode pattern, final long length) {
      final SyntaxNode identifier =
          pattern == null ? null : RustTrees.find(pattern, RustKinds.IDENTIFIER_PATTERN);
      final boolean whole =
          identifier != null && RustTrees.text(identifier).equals(RustTrees.text(pattern));
      if (length >= 0 && whole) {
        lengths.put(patternName(identifier), length);
      }
    }

    private long letLength(final SyntaxNode let) {
      final long declared = typeLength(RustTypeNames.declaredText(let));
      if (declared >= 0) {
        return declared;
      }
      final List<SyntaxNode> parts = let.children();
      for (int index = 0; index + 1 < parts.size(); index++) {
        if (RustTrees.isToken(parts.get(index), RustKinds.EQUALS)) {
          return literalLength(RustTrees.text(parts.get(index + 1)));
        }
      }
      return -1;
    }

    void reports(final SyntaxNode function, final String message, final List<RuleMatch> found) {
      scan(function, message, found);
    }

    private void scan(final SyntaxNode node, final String message, final List<RuleMatch> found) {
      if (RustKinds.EXPRESSION.equals(node.kind()) && outside(RustTrees.text(node))) {
        found.add(new RuleMatch(node.span(), message, List.of()));
      }
      for (final SyntaxNode child : node.children()) {
        if (!RustKinds.FUNCTION.equals(child.kind())) {
          scan(child, message, found);
        }
      }
    }

    private boolean outside(final String text) {
      final Matcher index = INDEX.matcher(text);
      if (index.matches()) {
        return known(index.group(1)) && number(index.group(2)) >= lengths.get(index.group(1));
      }
      final Matcher range = RANGE.matcher(text);
      return range.matches() && known(range.group(1)) && rangeOutside(range);
    }

    private boolean rangeOutside(final Matcher range) {
      final long length = lengths.get(range.group(1));
      final boolean inclusive = range.group(3) != null;
      final String end = range.group(4);
      final boolean startOut = range.group(2) != null && number(range.group(2)) > length;
      final boolean endOut = end != null && number(end) > (inclusive ? length - 1 : length);
      return startOut || endOut;
    }

    private boolean known(final String name) {
      return lengths.containsKey(name) && bindings.getOrDefault(name, 0) == 1;
    }
  }

  private static long number(final String digits) {
    final String plain = digits.replace("_", "");
    return plain.length() > MAX_DIGITS ? Long.MAX_VALUE : Long.parseLong(plain);
  }

  /** The length that the array type {@code written} states, or -1. */
  private static long typeLength(final String written) {
    final String bare = RustTypeText.bare(written);
    if (!bare.startsWith("[") || !bare.endsWith("]")) {
      return -1;
    }
    final String inner = bare.substring(1, bare.length() - 1);
    final String item = RustTypeText.untilTopLevel(inner, ';');
    return item.length() == inner.length() ? -1 : lengthOf(inner.substring(item.length() + 1));
  }

  /** The length of the array literal {@code written}, or -1. */
  private static long literalLength(final String written) {
    final String bare = RustTypeText.bare(written);
    if (!bare.startsWith("[") || bare.contains("\"") || bare.contains("'") || !spans(bare)) {
      return -1;
    }
    final String inner = bare.substring(1, bare.length() - 1);
    final String item = untilTopLevel(inner, ';');
    if (item.length() != inner.length()) {
      return lengthOf(inner.substring(item.length() + 1));
    }
    return elements(inner);
  }

  /** Whether the first bracket of {@code text} closes at its end. */
  private static boolean spans(final String text) {
    int depth = 0;
    for (int index = 0; index < text.length(); index++) {
      depth += depthChange(text.charAt(index));
      if (depth == 0 && index < text.length() - 1) {
        return false;
      }
    }
    return depth == 0;
  }

  private static int depthChange(final char c) {
    if (c == '[' || c == '(' || c == '{') {
      return 1;
    }
    return c == ']' || c == ')' || c == '}' ? -1 : 0;
  }

  private static String untilTopLevel(final String text, final char separator) {
    int depth = 0;
    for (int index = 0; index < text.length(); index++) {
      depth += depthChange(text.charAt(index));
      if (depth == 0 && text.charAt(index) == separator) {
        return text.substring(0, index);
      }
    }
    return text;
  }

  private static long elements(final String inner) {
    long count = 0;
    String rest = inner;
    while (!rest.isEmpty()) {
      final String item = untilTopLevel(rest, ',');
      count += item.isEmpty() ? 0 : 1;
      rest = item.length() >= rest.length() ? "" : rest.substring(item.length() + 1);
    }
    return count;
  }

  private static long lengthOf(final String digits) {
    final Matcher length = LENGTH.matcher(digits);
    return length.matches() ? number(length.group(1)) : -1;
  }
}
