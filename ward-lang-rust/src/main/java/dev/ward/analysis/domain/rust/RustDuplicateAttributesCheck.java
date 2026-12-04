package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.stream.Stream;

/**
 * Reports an attribute from a fixed set that a node carries more than once: each repeat after the
 * first, whatever its arguments, since the compiler applies the attribute only once.
 */
public final class RustDuplicateAttributesCheck extends RustSyntaxCheck {
  private static final Set<String> MACROS = Set.of("test", "bench", "cfg_eval", "test_case");
  private static final Set<String> UNUSED =
      Set.of(
          "inline",
          "cold",
          "track_caller",
          "no_mangle",
          "non_exhaustive",
          "must_use",
          "export_name",
          "used"
      );

  private final Set<String> names;

  private RustDuplicateAttributesCheck(final String message, final Set<String> names) {
    super(message);
    this.names = names;
  }

  /** The check of the test-like attributes that macros expand, such as {@code #[test]}. */
  public static RustDuplicateAttributesCheck macros(final String message) {
    return new RustDuplicateAttributesCheck(message, MACROS);
  }

  /** The check of the built-in attributes that the compiler ignores when they repeat. */
  public static RustDuplicateAttributesCheck builtins(final String message) {
    return new RustDuplicateAttributesCheck(message, UNUSED);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root).flatMap(this::repeats).toList();
  }

  private Stream<Span> repeats(final SyntaxNode owner) {
    final Set<String> seen = new HashSet<>();
    return RustAttributeSites.of(owner).stream()
        .filter(attribute -> names.contains(attribute.name()))
        .filter(attribute -> !seen.add(attribute.name()))
        .map(attribute -> attribute.node().span());
  }
}
