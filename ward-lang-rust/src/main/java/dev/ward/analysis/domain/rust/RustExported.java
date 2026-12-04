package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * The items that a library exports for certain. Ward reads one file at a time and cannot follow
 * {@code mod x;} or {@code pub use}, so it knows the exported items only in {@code lib.rs}: the
 * plain {@code pub} items of the crate root and of the inline {@code pub mod} blocks below it, the
 * {@code pub} methods of the inherent impls of those types, and the methods of the exported traits.
 * Items marked {@code #[doc(hidden)]} or {@code #[cfg(...)]} are left out.
 */
final class RustExported {
  private static final String LIB = "lib.rs";
  private static final String VISIBILITY = "visibility";
  private static final String PUBLIC = "pub";
  private static final String ASSOCIATED = "associatedItem";
  private static final String FUNCTION = "function_";
  private static final String MODULE = "module";
  private static final Set<String> NAMED = Set.of("struct_", "enumeration", "union_", "trait_");

  private RustExported() {}

  /** Where an exported function is declared. */
  enum Origin {
    ITEM,
    INHERENT,
    TRAIT_ITEM,
    TRAIT_IMPL
  }

  /**
   * One exported item.
   *
   * @param parent the node whose children include {@code holder}
   * @param holder the {@code item} or {@code associatedItem} node
   * @param definition the node that defines it, such as {@code function_}
   * @param start the node at which Clippy reports it: the item without its attributes
   * @param origin where it is declared
   */
  record Entry(
      SyntaxNode parent,
      SyntaxNode holder,
      SyntaxNode definition,
      SyntaxNode start,
      Origin origin
  ) {
    /** Whether the entry is a function. */
    boolean function() {
      return FUNCTION.equals(definition.kind());
    }

    /** The documentation of the entry. */
    RustItemDocs.Docs docs() {
      return RustItemDocs.of(parent, holder);
    }
  }

  /** The exported items of the file, or none when it is not {@code lib.rs}. */
  static List<Entry> of(final SyntaxNode root, final SourceUnit unit) {
    final List<Entry> entries = new ArrayList<>();
    if (unit != null && (unit.path().equals(LIB) || unit.path().endsWith("/" + LIB))) {
      container(root, entries);
    }
    return entries;
  }

  private static void container(final SyntaxNode node, final List<Entry> out) {
    final List<SyntaxNode> items = RustTrees.children(node, "item");
    final Map<String, Boolean> named = new HashMap<>();
    for (final SyntaxNode item : items) {
      final SyntaxNode definition = definition(item);
      if (definition != null && NAMED.contains(definition.kind())) {
        named.put(
            RustTrees.name(RustTrees.find(definition, "identifier")),
            exported(item) && plain(item)
        );
      }
    }
    for (final SyntaxNode item : items) {
      final SyntaxNode definition = definition(item);
      if (definition != null) {
        entry(node, item, definition, named, out);
      }
    }
  }

  private static void entry(
      final SyntaxNode parent,
      final SyntaxNode item,
      final SyntaxNode definition,
      final Map<String,
      Boolean> named,
      final List<Entry> out
  ) {
    if ("implementation".equals(definition.kind())) {
      implementation(parent, item, definition, named, out);
      return;
    }
    if (!exported(item) || !plain(item)) {
      return;
    }
    out.add(new Entry(parent, item, definition, start(item), Origin.ITEM));
    if ("trait_".equals(definition.kind())) {
      for (final SyntaxNode associated : RustTrees.children(definition, ASSOCIATED)) {
        member(definition, associated, Origin.TRAIT_ITEM, out);
      }
    } else if (MODULE.equals(definition.kind())) {
      container(definition, out);
    }
  }

  private static void implementation(
      final SyntaxNode parent,
      final SyntaxNode item,
      final SyntaxNode definition,
      final Map<String,
      Boolean> named,
      final List<Entry> out
  ) {
    if (!plain(item)) {
      return;
    }
    final SyntaxNode inherent = RustTrees.child(definition, "inherentImpl");
    final SyntaxNode body = inherent != null ? inherent : RustTrees.child(definition, "traitImpl");
    final String type = single(RustTrees.child(body, "type_"));
    if (type == null || !Boolean.TRUE.equals(named.get(type))) {
      return;
    }
    if (inherent != null) {
      for (final SyntaxNode associated : RustTrees.children(body, ASSOCIATED)) {
        if (publicMember(associated)) {
          member(body, associated, Origin.INHERENT, out);
        }
      }
      return;
    }
    final String trait = single(RustTrees.child(body, "typePath"));
    if (trait != null && Boolean.FALSE.equals(named.get(trait))) {
      return;
    }
    RustTrees.children(body, ASSOCIATED).forEach(
        associated -> member(body, associated, Origin.TRAIT_IMPL, out)
    );
  }

  private static void member(
      final SyntaxNode parent,
      final SyntaxNode associated,
      final Origin origin,
      final List<Entry> out
  ) {
    final SyntaxNode function = RustTrees.child(associated, FUNCTION);
    if (function != null && plain(associated)) {
      final SyntaxNode first = associated.children().stream()
          .filter(child -> !"outerAttribute".equals(child.kind()))
          .findFirst()
          .orElse(associated);
      out.add(new Entry(parent, associated, function, first, origin));
    }
  }

  private static boolean publicMember(final SyntaxNode associated) {
    return PUBLIC.equals(visibility(associated));
  }

  private static String visibility(final SyntaxNode holder) {
    final SyntaxNode vis = RustTrees.child(holder, VISIBILITY);
    return vis == null ? "" : RustTrees.text(vis);
  }

  /** The definition of an {@code item}: what follows the visibility. */
  private static SyntaxNode definition(final SyntaxNode item) {
    final SyntaxNode vis = RustTrees.child(item, "visItem");
    if (vis == null) {
      return null;
    }
    return vis.children().stream()
        .filter(child -> !VISIBILITY.equals(child.kind()) && !"comment".equals(child.kind()))
        .findFirst()
        .orElse(null);
  }

  private static boolean exported(final SyntaxNode item) {
    return PUBLIC.equals(visibility(RustTrees.child(item, "visItem")));
  }

  /** Whether the item has no attribute that makes its exposure uncertain. */
  private static boolean plain(final SyntaxNode holder) {
    return holder.children().stream()
        .filter(child -> "outerAttribute".equals(child.kind()))
        .map(RustTrees::text)
        .noneMatch(text -> text.startsWith("#[cfg") || text.equals("#[doc(hidden)]"));
  }

  private static SyntaxNode start(final SyntaxNode item) {
    return RustTrees.child(item, "visItem");
  }

  /** The name that a one-segment type or trait path spells, or null. */
  private static String single(final SyntaxNode node) {
    final SyntaxNode path = node == null ? null : RustTrees.find(node, "typePath");
    if (path == null || RustTrees.children(path, "typePathSegment").size() != 1) {
      return null;
    }
    return RustTrees.name(RustTrees.find(path, "identifier"));
  }
}
