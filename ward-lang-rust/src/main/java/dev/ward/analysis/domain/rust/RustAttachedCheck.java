package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Optional;
import java.util.regex.Pattern;
import java.util.stream.Stream;

/**
 * The lints about the comments and attributes that sit above an item: {@code ////} comments that
 * look like documentation, and a blank line between the documentation or the outer attributes and
 * the item they belong to. The {@code lint} option names which one runs.
 */
public final class RustAttachedCheck extends RustSyntaxCheck {
  private static final String FOUR_SLASHES = "four-forward-slashes";
  private static final String AFTER_DOCS = "empty-line-after-doc-comments";
  private static final String AFTER_ATTRIBUTE = "empty-line-after-outer-attr";
  private static final String COMMENT = "comment";
  private static final String ATTRIBUTE = "outerAttribute";
  private static final String ITEM = "item";
  private static final String ASSOCIATED = "associatedItem";
  private static final int SLASHES = 4;
  private static final Pattern LINE_END = Pattern.compile("\r\n|\n|\r");

  private final String lint;

  /**
   * Creates the check.
   *
   * @param message the message of each finding
   * @param lint {@code four-forward-slashes}, {@code empty-line-after-doc-comments} or {@code
   *     empty-line-after-outer-attr}
   * @throws IllegalArgumentException if the lint is not one of those
   */
  public RustAttachedCheck(final String message, final String lint) {
    super(message);
    if (!List.of(FOUR_SLASHES, AFTER_DOCS, AFTER_ATTRIBUTE).contains(lint)) {
      throw new IllegalArgumentException("unknown lint: " + lint);
    }
    this.lint = lint;
  }

  /** A comment or attribute above an item, with where it starts and ends. */
  private record Stop(boolean doc, Span span) {}

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    if (unit == null) {
      return List.of();
    }
    final List<String> lines = List.of(LINE_END.split(unit.text(), -1));
    final List<Span> found = new ArrayList<>();
    walk(root, lines, found);
    return found;
  }

  private void walk(final SyntaxNode node, final List<String> lines, final List<Span> found) {
    final List<SyntaxNode> children = node.children();
    for (int at = 0; at < children.size(); at++) {
      final SyntaxNode child = children.get(at);
      if (ITEM.equals(child.kind()) || ASSOCIATED.equals(child.kind())) {
        report(children, at, lines).ifPresent(found::add);
      }
      walk(child, lines, found);
    }
  }

  private Optional<Span> report(
      final List<SyntaxNode> siblings,
      final int at,
      final List<String> lines
  ) {
    final SyntaxNode item = siblings.get(at);
    final Optional<SyntaxNode> head = head(item);
    if (head.isEmpty()) {
      return Optional.empty();
    }
    if (FOUR_SLASHES.equals(lint)) {
      return ITEM.equals(item.kind()) ? fourSlashes(head.get().span(), lines) : Optional.empty();
    }
    final List<Stop> stops = stops(siblings, at, item, head.get());
    return stops.isEmpty() ? Optional.empty() : firstGap(stops, head.get().span(), lines);
  }

  private static Optional<SyntaxNode> head(final SyntaxNode item) {
    return item.children().stream()
        .filter(child -> !COMMENT.equals(child.kind()) && !ATTRIBUTE.equals(child.kind()))
        .findFirst();
  }

  private static List<Stop> stops(
      final List<SyntaxNode> siblings,
      final int at,
      final SyntaxNode item,
      final SyntaxNode head
  ) {
    final List<Stop> stops = new ArrayList<>();
    for (int back = at - 1; back >= 0 && COMMENT.equals(siblings.get(back).kind()); back--) {
      final String text = siblings.get(back).fields().getOrDefault("text", "");
      if (Boolean.TRUE.equals(RustDocBlocks.docStyle(text))) {
        break;
      }
      if (RustDocBlocks.docStyle(text) != null) {
        stops.add(new Stop(true, siblings.get(back).span()));
      }
    }
    item.children().stream()
        .takeWhile(child -> child != head)
        .filter(child -> ATTRIBUTE.equals(child.kind()) || isDoc(child))
        .forEach(child -> stops.add(new Stop(isDoc(child), child.span())));
    stops.sort(Comparator.comparingInt(stop -> stop.span().startOffset()));
    return stops;
  }

  private static boolean isDoc(final SyntaxNode node) {
    return COMMENT.equals(node.kind())
        && Boolean.FALSE.equals(RustDocBlocks.docStyle(node.fields().getOrDefault("text", "")));
  }

  private Optional<Span> firstGap(
      final List<Stop> stops,
      final Span head,
      final List<String> lines
  ) {
    final List<Stop> chain = Stream.concat(
        stops.stream(),
        Stream.of(new Stop(false, head))
    ).toList();
    for (int at = 0; at + 1 < chain.size(); at++) {
      final Span before = chain.get(at).span();
      final Span after = chain.get(at + 1).span();
      if (after.startLine() - before.endLine() > 1 && emptyGap(before, after, lines)) {
        final boolean wanted = chain.get(at).doc() == AFTER_DOCS.equals(lint);
        return wanted ? Optional.of(before) : Optional.empty();
      }
    }
    return Optional.empty();
  }

  /** Whether only blanks and plain comments lie between the stops, with at least one blank line. */
  private static boolean emptyGap(final Span before, final Span after, final List<String> lines) {
    boolean blank = false;
    boolean block = false;
    for (int line = before.endLine() + 1; line < after.startLine(); line++) {
      final String text = line <= lines.size() ? lines.get(line - 1).strip() : "";
      if (text.isEmpty() && !block) {
        blank = true;
      } else if (block) {
        block = !text.contains("*/");
      } else if (text.startsWith("/*") && !text.startsWith("/**") && !text.startsWith("/*!")) {
        block = !text.contains("*/");
      } else if (!plainComment(text)) {
        return false;
      }
    }
    return blank;
  }

  private static boolean plainComment(final String text) {
    return text.startsWith("//") && !text.startsWith("///") && !text.startsWith("//!");
  }

  /** The first line of the {@code ////} comments above the item, or empty when it has none. */
  private static Optional<Span> fourSlashes(final Span head, final List<String> lines) {
    Optional<Span> top = Optional.empty();
    for (int line = head.startLine() - 1; line >= 1; line--) {
      final String text = lines.get(line - 1).strip();
      if (!text.isEmpty() && !text.startsWith("//") && !text.startsWith("#[")) {
        break;
      }
      if (text.startsWith("////")
          && (text.length() == SLASHES || "/!".indexOf(text.charAt(SLASHES)) < 0)) {
        top = Optional.of(slashSpan(line, lines.get(line - 1)));
      }
    }
    return top;
  }

  private static Span slashSpan(final int line, final String text) {
    final int column = text.indexOf("////") + 1;
    return new Span(line, column, line, column + SLASHES, 0, SLASHES);
  }
}
