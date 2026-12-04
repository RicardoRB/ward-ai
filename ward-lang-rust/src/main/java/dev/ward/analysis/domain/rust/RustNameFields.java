package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.Locale;

/** The struct field name lint: fields that repeat the struct name or share an affix. */
final class RustNameFields {
  private static final String IDENTIFIER = "identifier";
  private static final int FIELD_THRESHOLD = 3;

  private RustNameFields() {}

  static void fields(final SyntaxNode vis, final SyntaxNode definition, final List<Span> found) {
    final SyntaxNode named = RustTrees.child(definition, "structStruct");
    if (!"struct_".equals(definition.kind()) || named == null) {
      return;
    }
    final List<SyntaxNode> fields = RustTrees.all(named, "structField");
    if (fields.size() < FIELD_THRESHOLD) {
      return;
    }
    final List<String> names = fields.stream()
        .map(field -> RustTrees.name(RustTrees.child(field, IDENTIFIER)))
        .toList();
    final List<String> struct = List.of(snake(RustNameCheck.name(definition)).split("_"));
    for (int at = 0; at < fields.size(); at++) {
      repeated(struct, names.get(at), fields.get(at), found);
    }
    if (affix(names)) {
      found.add(vis.span());
    }
  }

  private static void repeated(
      final List<String> struct,
      final String field,
      final SyntaxNode node,
      final List<Span> found
  ) {
    final List<String> words = List.of(field.split("_", -1));
    if (words.size() < struct.size()) {
      return;
    }
    if (RustNameWords.commonPrefix(struct, words) == struct.size()) {
      found.add(node.span());
    }
    if (words.size() > struct.size() && RustNameWords.commonSuffix(
        struct,
        words
    ) == struct.size()) {
      found.add(node.span());
    }
  }

  private static boolean affix(final List<String> names) {
    final List<List<String>> splits = names.stream().map(
        name -> List.of(name.split("_", -1))
    ).toList();
    if (splits.stream().anyMatch(words -> words.size() == 1)) {
      return false;
    }
    final List<String> first = splits.get(0);
    int pre = first.size();
    int post = first.size();
    for (final List<String> words : splits) {
      pre = Math.min(pre, RustNameWords.commonPrefix(first, words));
      post = Math.min(post, RustNameWords.commonSuffix(first, words));
    }
    final boolean prefix = pre > 0 && !String.join("_", first.subList(0, pre)).matches("_*");
    final boolean postfix = post > 0 && !String.join(
        "_",
        first.subList(first.size() - post, first.size())
    ).isEmpty();
    return prefix || postfix;
  }

  private static String snake(final String name) {
    final StringBuilder out = new StringBuilder();
    for (final String word : RustNameWords.camelWords(name)) {
      if (out.length() > 0) {
        out.append('_');
      }
      out.append(word.toLowerCase(Locale.ROOT));
    }
    return out.toString();
  }
}
