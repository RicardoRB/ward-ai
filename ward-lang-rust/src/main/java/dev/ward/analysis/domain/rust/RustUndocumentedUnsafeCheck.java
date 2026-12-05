package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Optional;
import java.util.regex.Pattern;
import java.util.stream.Stream;

/**
 * Reports an {@code unsafe} block or {@code unsafe impl} that no {@code SAFETY:} comment explains.
 * The comment may sit on the line of the {@code unsafe} keyword, or in the comment lines (and
 * attribute lines) right above it or above the statement that holds it.
 */
public final class RustUndocumentedUnsafeCheck extends RustSyntaxCheck {
  private static final String UNSAFE_BLOCK = "unsafeBlockExpression";
  private static final String TRAIT_IMPL = "traitImpl";
  private static final String UNSAFE = "'unsafe'";
  private static final Pattern LINE_END = Pattern.compile("\r\n|\n|\r");
  private static final Pattern SAME_LINE =
      Pattern.compile("(?://|/\\*).*safety:", Pattern.CASE_INSENSITIVE);
  private static final Pattern COMMENT_LINE = Pattern.compile("^(?://|/\\*|\\*).*|.*\\*/$");
  private static final Pattern NOTE = Pattern.compile("safety:", Pattern.CASE_INSENSITIVE);
  private static final String ATTRIBUTE = "#[";

  /** Creates the check with the message of each finding. */
  public RustUndocumentedUnsafeCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    if (unit == null) {
      return List.of();
    }
    return sites(root, 0, List.of(LINE_END.split(unit.text(), -1))).toList();
  }

  private static Stream<Span> sites(
      final SyntaxNode node,
      final int statementLine,
      final List<String> lines
  ) {
    final int line = RustKinds.STATEMENT.equals(
        node.kind()
    ) ? node.span().startLine() : statementLine;
    final Stream<Span> own =
        keyword(node).filter(token -> !documented(lines, token.startLine(), line)).stream();
    return Stream.concat(own, node.children().stream().flatMap(child -> sites(child, line, lines)));
  }

  private static Optional<Span> keyword(final SyntaxNode node) {
    if (!UNSAFE_BLOCK.equals(node.kind()) && !TRAIT_IMPL.equals(node.kind())) {
      return Optional.empty();
    }
    return node.children().stream()
        .filter(child -> UNSAFE.equals(child.kind()))
        .findFirst()
        .map(SyntaxNode::span);
  }

  private static boolean documented(
      final List<String> lines,
      final int keywordLine,
      final int statementLine
  ) {
    return explained(lines, keywordLine) || statementLine > 0 && explained(lines, statementLine);
  }

  private static boolean explained(final List<String> lines, final int line) {
    return SAME_LINE.matcher(text(lines, line)).find() || commentedAbove(lines, line);
  }

  private static boolean commentedAbove(final List<String> lines, final int line) {
    for (int above = line - 1; above >= 1; above--) {
      final String text = text(lines, above).strip();
      if (COMMENT_LINE.matcher(text).matches()) {
        if (NOTE.matcher(text).find()) {
          return true;
        }
      } else if (!text.startsWith(ATTRIBUTE)) {
        return false;
      }
    }
    return false;
  }

  private static String text(final List<String> lines, final int line) {
    return line >= 1 && line <= lines.size() ? lines.get(line - 1) : "";
  }
}
