package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.stream.Stream;

/**
 * Reports a representation hint that the {@code #[repr(..)]} attributes of one item state more
 * than once, in one attribute or in several: the finding is at the first mention of the hint.
 */
public final class RustRepeatedReprsCheck extends RustSyntaxCheck {
  private static final String REPR = "repr";
  private static final String OPEN = "(";
  private static final String CLOSE = ")";
  private static final String COMMA = ",";

  /** Creates the check with the message of each finding. */
  public RustRepeatedReprsCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root).flatMap(RustRepeatedReprsCheck::repeated).toList();
  }

  private static Stream<Span> repeated(final SyntaxNode owner) {
    final List<List<SyntaxNode>> hints =
        RustAttributeSites.of(owner).stream()
            .filter(attribute -> REPR.equals(attribute.name()))
            .flatMap(attribute -> hints(attribute.node()).stream())
            .toList();
    final Set<String> seen = new HashSet<>();
    final Set<String> repeats = new HashSet<>();
    for (final List<SyntaxNode> hint : hints) {
      final String text = spelled(hint);
      if (!seen.add(text)) {
        repeats.add(text);
      }
    }
    return hints.stream()
        .filter(hint -> repeats.remove(spelled(hint)))
        .map(hint -> hint.get(0).span());
  }

  private static List<SyntaxNode> emptyHint() {
    return new ArrayList<>();
  }

  private static String spelled(final List<SyntaxNode> hint) {
    return hint.stream().map(RustLeaves::text).reduce("", String::concat);
  }

  /** The tokens of each comma-separated hint inside the parentheses of the attribute. */
  private static List<List<SyntaxNode>> hints(final SyntaxNode attribute) {
    final List<SyntaxNode> leaves = RustLeaves.of(attribute).toList();
    final List<List<SyntaxNode>> hints = new ArrayList<>();
    List<SyntaxNode> current = emptyHint();
    int depth = 0;
    boolean inside = false;
    for (final SyntaxNode leaf : leaves) {
      final String text = RustLeaves.text(leaf);
      if (!inside) {
        inside = OPEN.equals(text);
      } else if (depth == 0 && (COMMA.equals(text) || CLOSE.equals(text))) {
        if (!current.isEmpty()) {
          hints.add(current);
        }
        current = emptyHint();
      } else {
        depth += OPEN.equals(text) ? 1 : CLOSE.equals(text) ? -1 : 0;
        current.add(leaf);
      }
    }
    return hints;
  }
}
