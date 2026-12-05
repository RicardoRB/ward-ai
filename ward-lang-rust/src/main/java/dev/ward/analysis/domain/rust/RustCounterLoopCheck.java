package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Optional;
import java.util.regex.Pattern;
import java.util.stream.IntStream;

/**
 * Reports a {@code for} loop right after {@code let mut i = <integer>;} whose body adds one to
 * {@code i} in a statement of its own and touches it nowhere else, where the loop never leaves its
 * iteration early and nothing reads {@code i} after the loop: {@code enumerate} counts the items.
 */
public final class RustCounterLoopCheck extends RustSyntaxCheck {
  private static final String SUFFIX = "(?:_?[iu](?:8|16|32|64|128|size))?";
  private static final Pattern START = Pattern.compile("^\\d[\\d_]*" + SUFFIX + "$");
  private static final int ASSIGNMENT_PARTS = 3;
  private static final int OPERATOR = 1;
  private static final List<String> LEAVES =
      List.of(RustKinds.CONTINUE, RustKinds.BREAK, RustKinds.RETURN, RustKinds.QUESTION);

  /** Creates the check with the message of each finding. */
  public RustCounterLoopCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root)
        .filter(node -> RustKinds.STATEMENTS.equals(node.kind()))
        .flatMap(statements -> loops(code(statements)).stream())
        .toList();
  }

  private static List<Span> loops(final List<SyntaxNode> statements) {
    return IntStream.range(0, statements.size() - 1)
        .mapToObj(index -> counted(statements, index))
        .flatMap(Optional::stream)
        .toList();
  }

  private static Optional<Span> counted(final List<SyntaxNode> statements, final int index) {
    final Optional<RustLets.Let> let = RustLets.simple(statements.get(index)).filter(
        RustCounterLoopCheck::starts
    );
    if (let.isEmpty()) {
      return Optional.empty();
    }
    final String name = let.get().name();
    final int next = loopIndex(statements, index, name);
    if (next < 0 || !counts(RustLoops.forLoop(statements.get(next)).get(), name)) {
      return Optional.empty();
    }
    final boolean readAfter = statements.subList(next + 1, statements.size()).stream()
        .anyMatch(rest -> RustNames.mentions(rest, name) != 0);
    return readAfter ? Optional.empty() : Optional.of(statements.get(next).span());
  }

  private static boolean starts(final RustLets.Let let) {
    return let.mutable()
        && let.init() != null
        && START.matcher(RustTrees.text(let.init())).matches();
  }

  private static int loopIndex(
      final List<SyntaxNode> statements,
      final int from,
      final String name
  ) {
    for (int next = from + 1; next < statements.size(); next++) {
      if (RustLoops.forLoop(statements.get(next)).isPresent()) {
        return next;
      }
      if (RustNames.mentions(statements.get(next), name) != 0) {
        return -1;
      }
    }
    return -1;
  }

  private static boolean counts(final RustLoops.ForLoop loop, final String name) {
    final SyntaxNode body = loop.body();
    final Pattern step = Pattern.compile(Pattern.quote(name) + "\\+=1" + SUFFIX);
    return loop.pattern() != null
        && loop.iterable() != null
        && RustLoops.statements(body).stream()
            .filter(statement -> step.matcher(RustLoops.text(statement)).matches())
            .count() == 1
        && assignments(body, name) == 1
        && walk(body).noneMatch(node -> node.children().isEmpty() && LEAVES.contains(node.kind()))
        && !RustTrees.text(body).contains("&mut" + name)
        && RustNames.mentions(loop.iterable(), name) == 0
        && RustNames.mentions(loop.pattern(), name) == 0;
  }

  private static long assignments(final SyntaxNode body, final String name) {
    return walk(body)
        .filter(node -> RustKinds.EXPRESSION.equals(node.kind()))
        .filter(node -> assigns(code(node), name))
        .count();
  }

  private static boolean assigns(final List<SyntaxNode> parts, final String name) {
    return parts.size() == ASSIGNMENT_PARTS
        && (RustKinds.COMPOUND_ASSIGN.equals(parts.get(OPERATOR).kind())
            || RustKinds.EQUALS.equals(parts.get(OPERATOR).kind()))
        && RustTrees.text(parts.get(0)).equals(name);
  }
}
