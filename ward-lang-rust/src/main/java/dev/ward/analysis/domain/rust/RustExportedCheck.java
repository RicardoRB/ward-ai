package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.regex.Pattern;

/**
 * The lints about the public interface of a library: a missing {@code # Safety} or {@code # Errors}
 * section, a first documentation paragraph that is too long, and a public function without
 * {@code #[inline]}. They look only at the items that {@link RustExported} knows are exported, so a
 * file other than {@code lib.rs} gets no finding. The {@code lint} option names which one runs.
 */
public final class RustExportedCheck extends RustSyntaxCheck {
  private static final String SAFETY = "missing-safety-doc";
  private static final String ERRORS = "missing-errors-doc";
  private static final String LONG_PARAGRAPH = "too-long-first-doc-paragraph";
  private static final String INLINE = "missing-inline-in-public-items";
  private static final Pattern SAFETY_HEADING = Pattern.compile(
      "^ {0,3}#{1,6} +(?:Safety|SAFETY) *$"
  );
  private static final Pattern ERRORS_HEADING = Pattern.compile("^ {0,3}#{1,6} +Errors *$");
  // a proc macro entry point only exists in a proc-macro crate, which Clippy leaves out
  private static final Set<String> INLINE_ATTRIBUTES =
      Set.of("#[inline", "#[no_mangle", "#[export_name", "#[proc_macro");
  private static final int LONGEST_PARAGRAPH = 200;
  private static final int MARKER = 3;

  private final String lint;

  /**
   * Creates the check.
   *
   * @param message the message of each finding
   * @param lint the lint to run
   * @throws IllegalArgumentException if the lint is not known
   */
  public RustExportedCheck(final String message, final String lint) {
    super(message);
    if (!List.of(SAFETY, ERRORS, LONG_PARAGRAPH, INLINE).contains(lint)) {
      throw new IllegalArgumentException("unknown exported lint: " + lint);
    }
    this.lint = lint;
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    final List<Span> found = new ArrayList<>();
    for (final RustExported.Entry entry : RustExported.of(root, unit)) {
      final Span span = report(entry);
      if (span != null) {
        found.add(span);
      }
    }
    return found;
  }

  private Span report(final RustExported.Entry entry) {
    return switch (lint) {
      case SAFETY -> unsafeItem(entry) && !heading(
          entry,
          SAFETY_HEADING
      ) ? entry.start().span() : null;
      case ERRORS -> returnsResult(entry) && !heading(entry, ERRORS_HEADING)
          ? entry.start().span()
          : null;
      case LONG_PARAGRAPH -> longParagraph(entry);
      default -> unmarked(entry) ? entry.start().span() : null;
    };
  }

  private static boolean unsafeItem(final RustExported.Entry entry) {
    if (RustExported.Origin.TRAIT_IMPL == entry.origin()) {
      return false;
    }
    final SyntaxNode definition = entry.definition();
    if (entry.function()) {
      return RustTrees.leaf(RustTrees.child(definition, "functionQualifiers"), "'unsafe'") != null;
    }
    return "trait_".equals(definition.kind()) && RustTrees.child(definition, "'unsafe'") != null;
  }

  private static boolean returnsResult(final RustExported.Entry entry) {
    if (!entry.function() || RustExported.Origin.TRAIT_IMPL == entry.origin()) {
      return false;
    }
    final SyntaxNode returned = RustTrees.child(entry.definition(), "functionReturnType");
    final SyntaxNode type = returned == null ? null : RustTrees.find(returned, "type_");
    final SyntaxNode bounds = type == null ? null : RustTrees.child(type, "typeNoBounds");
    final SyntaxNode single =
        bounds == null ? null : RustTrees.child(bounds, "traitObjectTypeOneBound");
    if (single == null || RustTrees.child(single, "'dyn'") != null) {
      return false;
    }
    final List<SyntaxNode> segments =
        RustTrees.children(RustTrees.find(single, "typePath"), "typePathSegment");
    return !segments.isEmpty() && "Result".equals(
        RustTrees.name(RustTrees.find(segments.get(segments.size() - 1), "identifier"))
    );
  }

  private static boolean heading(final RustExported.Entry entry, final Pattern pattern) {
    return entry.docs().rows().stream()
        .filter(row -> !row.code())
        .anyMatch(row -> pattern.matcher(row.line().text()).matches());
  }

  private static boolean unmarked(final RustExported.Entry entry) {
    return entry.function()
        && RustTrees.child(entry.definition(), "blockExpression") != null
        && INLINE_ATTRIBUTES.stream().noneMatch(entry.docs()::has);
  }

  /** The start of the documentation when its first paragraph is long and another follows. */
  private static Span longParagraph(final RustExported.Entry entry) {
    if (RustExported.Origin.ITEM != entry.origin()) {
      return null;
    }
    final List<RustDocBlocks.Line> lines = entry.docs().lines();
    int end = 0;
    final StringBuilder paragraph = new StringBuilder();
    while (end < lines.size() && !lines.get(end).text().isBlank()) {
      paragraph.append(paragraph.isEmpty() ? "" : "\n").append(lines.get(end).text().strip());
      end++;
    }
    final boolean more = lines.subList(end, lines.size()).stream().anyMatch(
        line -> !line.text().isBlank()
    );
    return paragraph.length() > LONGEST_PARAGRAPH && more ? lines.get(0).span(
        -MARKER,
        MARKER
    ) : null;
  }
}
