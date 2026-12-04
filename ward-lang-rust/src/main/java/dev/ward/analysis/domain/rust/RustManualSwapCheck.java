package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Optional;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.IntStream;

/**
 * Reports {@code let t = a; a = b; b = t;} where {@code a} and {@code b} are names, field paths or
 * dereferences of those ({@code x}, {@code self.n}, {@code *p}), and {@code t} is not read later:
 * {@code std::mem::swap(&mut a, &mut b)} swaps them. An indexed place is left alone, since only
 * some indexable types can be swapped by index.
 */
public final class RustManualSwapCheck extends RustSyntaxCheck {
  private static final String PLACE = "\\*?[A-Za-z_]\\w*(?:\\.\\w+)*";
  private static final int WINDOW = 3;
  private static final Pattern PLACE_ONLY = Pattern.compile("^" + PLACE + "$");
  private static final Pattern FIRST_ASSIGNMENT = Pattern.compile(
      "^(" + PLACE + ")=(" + PLACE + ");$"
  );

  /** Creates the check with the message of each finding. */
  public RustManualSwapCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root)
        .filter(node -> RustKinds.STATEMENTS.equals(node.kind()))
        .flatMap(statements -> swaps(code(statements)).stream())
        .toList();
  }

  private static List<Span> swaps(final List<SyntaxNode> statements) {
    return IntStream.rangeClosed(0, statements.size() - WINDOW)
        .filter(index -> swaps(statements, index))
        .mapToObj(index -> statements.get(index).span())
        .toList();
  }

  private static boolean swaps(final List<SyntaxNode> statements, final int index) {
    final Optional<RustLets.Let> let = RustLets.simple(statements.get(index));
    if (let.isEmpty() || let.get().init() == null) {
      return false;
    }
    final String temp = let.get().name();
    final String first = RustTrees.text(let.get().init());
    final Matcher assignment = FIRST_ASSIGNMENT.matcher(RustTrees.text(statements.get(index + 1)));
    if (!PLACE_ONLY.matcher(first).matches() || !assignment.matches()) {
      return false;
    }
    final String second = assignment.group(2);
    return first.equals(assignment.group(1))
        && !first.equals(second)
        && RustTrees.text(statements.get(index + 2)).equals(second + "=" + temp + ";")
        && statements.subList(index + WINDOW, statements.size()).stream()
            .allMatch(rest -> RustNames.mentions(rest, temp) == 0);
  }
}
