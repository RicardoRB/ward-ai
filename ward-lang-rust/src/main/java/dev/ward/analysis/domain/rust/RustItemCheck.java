package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;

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
  private static final String SRC = "src";
  private static final String TESTS = "tests";
  private static final String ITEM = "item";
  private static final String VIS_ITEM = "visItem";
  private static final String MODULE = "module";
  private static final String OUTER = "outerAttribute";
  private static final String OPEN = "'{'";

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
      if (SRC.equals(part)) {
        return false;
      }
      if (TESTS.equals(part)) {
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
      RustItemScans.afterTests(items, found);
    } else if (MULTIPLE.equals(lint)) {
      RustItemScans.multiple(items, inTests, found);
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
    final Optional<SyntaxNode> body = RustItemScans.definition(item);
    if (body.isEmpty()) {
      return;
    }
    final SyntaxNode definition = body.get();
    final boolean tests = inTests || RustItemScans.cfgTest(item);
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
}
