package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Optional;
import java.util.Set;

/**
 * The lints about how the items of one module are laid out: inline modules, a module named like
 * its parent, a union without a stable layout, items after the test module, and inherent impls of
 * one type that could be one block. The {@code lint} option names which one runs.
 */
public final class RustItemCheck extends RustSyntaxCheck {
  private static final String INLINE = "inline-modules";
  private static final String INCEPTION = "module-inception";
  private static final String UNION = "default-union-representation";
  private static final String AFTER_TESTS = "items-after-test-module";
  private static final String MULTIPLE = "multiple-inherent-impl";
  private static final String MOD_FILES = "mod-module-files";
  private static final String MOD_FILE_NAME = "mod.rs";
  private static final String ITEM = "item";
  private static final String VIS_ITEM = "visItem";
  private static final String MODULE = "module";
  private static final String OUTER = "outerAttribute";
  private static final String OPEN = "'{'";
  private static final String CFG_TEST = "#[cfg(test)]";

  private final String lint;

  /**
   * Creates the check.
   *
   * @param message the message of each finding
   * @param lint the lint to run
   * @throws IllegalArgumentException if the lint is not known
   */
  public RustItemCheck(final String message, final String lint) {
    super(message);
    if (!List.of(INLINE, INCEPTION, UNION, AFTER_TESTS, MULTIPLE, MOD_FILES).contains(lint)) {
      throw new IllegalArgumentException("unknown item lint: " + lint);
    }
    this.lint = lint;
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    if (MOD_FILES.equals(lint)) {
      return modFile(root, unit);
    }
    final List<Span> found = new ArrayList<>();
    container(root, "", false, found);
    return found;
  }

  /** The start of a file named {@code mod.rs}, which holds a module in the old layout. */
  private static List<Span> modFile(final SyntaxNode root, final SourceUnit unit) {
    if (unit == null) {
      return List.of();
    }
    final String path = unit.path();
    final boolean named = path.equals(MOD_FILE_NAME) || path.endsWith("/" + MOD_FILE_NAME);
    return named && !integrationTests(path) ? List.of(root.span()) : List.of();
  }

  /** Whether a {@code tests} directory sits before any {@code src} one: the shared-module pattern. */
  private static boolean integrationTests(final String path) {
    for (final String part : path.split("/")) {
      if ("src".equals(part)) {
        return false;
      }
      if ("tests".equals(part)) {
        return true;
      }
    }
    return false;
  }

  /** Visits the items of a module body, or of the crate. */
  private void container(
      final SyntaxNode node,
      final String name,
      final boolean inTests,
      final List<Span> found
  ) {
    final List<SyntaxNode> items = node.children().stream()
        .filter(child -> ITEM.equals(child.kind()))
        .toList();
    if (AFTER_TESTS.equals(lint)) {
      afterTests(items, found);
    } else if (MULTIPLE.equals(lint)) {
      multiple(items, inTests, found);
    }
    for (final SyntaxNode item : items) {
      single(item, name, inTests, found);
    }
  }

  private void single(
      final SyntaxNode item,
      final String name,
      final boolean inTests,
      final List<Span> found
  ) {
    final Optional<SyntaxNode> body = definition(item);
    if (body.isEmpty()) {
      return;
    }
    final SyntaxNode definition = body.get();
    final boolean tests = inTests || cfgTest(item);
    if (UNION.equals(lint) && "union_".equals(definition.kind())) {
      union(item, definition, found);
    }
    if (MODULE.equals(definition.kind())) {
      module(item, definition, name, tests, found);
    }
  }

  private void module(
      final SyntaxNode item,
      final SyntaxNode module,
      final String parent,
      final boolean tests,
      final List<Span> found
  ) {
    final String name = RustTrees.name(RustTrees.child(module, "identifier"));
    final boolean inline = module.children().stream().anyMatch(child -> OPEN.equals(child.kind()));
    final Span span = item.children().stream()
        .filter(child -> VIS_ITEM.equals(child.kind()))
        .findFirst()
        .map(SyntaxNode::span)
        .orElse(item.span());
    if (!tests && INLINE.equals(lint) && inline) {
      found.add(span);
    }
    if (!tests && INCEPTION.equals(lint) && !parent.isEmpty() && parent.equals(name)) {
      found.add(span);
    }
    if (inline) {
      container(module, name, tests, found);
    }
  }

  private static Optional<SyntaxNode> definition(final SyntaxNode item) {
    return item.children().stream()
        .filter(child -> VIS_ITEM.equals(child.kind()))
        .flatMap(child -> child.children().stream())
        .filter(child -> !"visibility".equals(child.kind()) && !"comment".equals(child.kind()))
        .findFirst();
  }

  private static boolean cfgTest(final SyntaxNode item) {
    return item.children().stream()
        .anyMatch(child -> OUTER.equals(child.kind()) && CFG_TEST.equals(RustTrees.text(child)));
  }

  private static void union(final SyntaxNode item, final SyntaxNode union, final List<Span> found) {
    final long fields = RustTrees.all(union, "structField").size();
    final boolean stable = item.children().stream()
        .filter(child -> OUTER.equals(child.kind()))
        .map(RustTrees::text)
        .anyMatch(RustItemCheck::reprC);
    if (fields >= 2 && !stable) {
      found.add(
          item.children().stream()
              .filter(child -> VIS_ITEM.equals(child.kind()))
              .findFirst()
              .map(SyntaxNode::span)
              .orElse(item.span())
      );
    }
  }

  private static boolean reprC(final String attribute) {
    if (!attribute.startsWith("#[repr(") || !attribute.endsWith(")]")) {
      return false;
    }
    final String arguments = attribute.substring("#[repr(".length(), attribute.length() - 2);
    return List.of(arguments.split(",")).contains("C");
  }

  private static void afterTests(final List<SyntaxNode> items, final List<Span> found) {
    for (int at = 0; at < items.size(); at++) {
      if (isTestModule(items.get(at))) {
        final List<SyntaxNode> after = items.subList(at + 1, items.size());
        final boolean modules = after.stream()
            .anyMatch(item -> definition(item).filter(d -> MODULE.equals(d.kind())).isPresent());
        if (!after.isEmpty() && !modules) {
          found.add(definition(items.get(at)).orElse(items.get(at)).span());
        }
        return;
      }
    }
  }

  private static boolean isTestModule(final SyntaxNode item) {
    return cfgTest(item) && definition(item)
        .filter(d -> MODULE.equals(d.kind()))
        .filter(d -> d.children().stream().anyMatch(child -> OPEN.equals(child.kind())))
        .isPresent();
  }

  private static void multiple(
      final List<SyntaxNode> items,
      final boolean inTests,
      final List<Span> found
  ) {
    final Set<String> seen = new HashSet<>();
    for (final SyntaxNode item : items) {
      final Optional<SyntaxNode> inherent = definition(item)
          .filter(d -> "implementation".equals(d.kind()))
          .flatMap(
              d -> d.children().stream()
                  .filter(child -> "inherentImpl".equals(child.kind()))
                  .findFirst()
          );
      if (inherent.isPresent() && !seen.add(signature(inherent.get(), inTests || cfgTest(item)))) {
        found.add(definition(item).orElse(item).span());
      }
    }
  }

  private static String signature(final SyntaxNode impl, final boolean tests) {
    final StringBuilder out = new StringBuilder().append(tests);
    for (final SyntaxNode child : impl.children()) {
      if (List.of("genericParams", "type_", "whereClause").contains(child.kind())) {
        out.append('|').append(RustTrees.text(child));
      }
    }
    return out.toString();
  }
}
