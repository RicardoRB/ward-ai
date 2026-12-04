package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.function.Function;

/**
 * The lints that read the text of documentation comments as Markdown, as Clippy's {@code doc}
 * lints do. The {@code lint} option names which one runs; a block of {@code #[doc(hidden)]}
 * documentation, and one that begins with {@code !}, which is a mistyped inner comment, are left
 * alone, as Clippy leaves them.
 */
public final class RustDocCheck extends RustSyntaxCheck {
  /** The lints, by their name in the {@code lint} option. */
  private static final Map<String, Function<List<RustDocMarkdown.Row>, List<Span>>> LINTS =
      Map.ofEntries(
          Map.entry("doc-broken-link", RustDocLinks::brokenLinks),
          Map.entry("doc-lazy-continuation", RustDocLists::lazy),
          Map.entry("doc-link-with-quotes", RustDocLinks::quotedLinks),
          Map.entry("doc-markdown", RustDocWords::words),
          Map.entry("doc-nested-refdefs", RustDocLinks::nestedDefinitions),
          Map.entry("doc-overindented-list-items", RustDocLists::overindented),
          Map.entry("doc-paragraphs-missing-punctuation", RustDocParagraphs::missingPunctuation),
          Map.entry("doc-suspicious-footnotes", RustDocLinks::footnotes),
          Map.entry("needless-doctest-main", RustDocExamples::neededMain),
          Map.entry("tabs-in-doc-comments", RustDocCheck::tabs),
          Map.entry("test-attr-in-doctest", RustDocExamples::testAttributes)
      );
  private static final int MARKER = 3;
  private static final String EMPTY = "empty-docs";
  private static final String SUSPICIOUS = "suspicious-doc-comments";

  private final String lint;

  /**
   * Creates the check.
   *
   * @param message the message of each finding
   * @param lint the lint to run, one of the names this class knows
   * @throws IllegalArgumentException if the lint is not known
   */
  public RustDocCheck(final String message, final String lint) {
    super(message);
    if (!LINTS.containsKey(lint) && !EMPTY.equals(lint) && !SUSPICIOUS.equals(lint)) {
      throw new IllegalArgumentException("unknown doc lint: " + lint);
    }
    this.lint = lint;
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    final List<Span> found = new ArrayList<>();
    for (final RustDocBlocks.Block block : RustDocBlocks.of(root)) {
      if (!block.hidden()) {
        found.addAll(spans(block));
      }
    }
    return found;
  }

  /** The outer documentation lines that start with {@code !}, which is a mistyped inner comment. */
  private static List<Span> suspicious(final RustDocBlocks.Block block) {
    return block.lines().stream()
        .filter(line -> line.text().startsWith("!"))
        .map(line -> line.span(-MARKER, line.text().length() + MARKER))
        .toList();
  }

  /** Each run of tab characters in the documentation text, code blocks included. */
  private static List<Span> tabs(final List<RustDocMarkdown.Row> rows) {
    final List<Span> found = new ArrayList<>();
    for (final RustDocMarkdown.Row row : rows) {
      final String text = row.line().text();
      int at = text.indexOf('\t');
      while (at >= 0) {
        int end = at;
        while (end < text.length() && text.charAt(end) == '\t') {
          end++;
        }
        found.add(row.line().span(at, end - at));
        at = text.indexOf('\t', end);
      }
    }
    return found;
  }

  private List<Span> spans(final RustDocBlocks.Block block) {
    final boolean empty = block.lines().stream().allMatch(line -> line.text().isBlank());
    if (EMPTY.equals(lint)) {
      return empty ? List.of(block.node().span()) : List.of();
    }
    if (SUSPICIOUS.equals(lint)) {
      return block.inner() ? List.of() : suspicious(block);
    }
    final boolean mistyped = !block.inner() && block.lines().get(0).text().startsWith("!");
    if (empty || mistyped) {
      return List.of();
    }
    return LINTS.get(lint).apply(RustDocMarkdown.rows(block));
  }
}
