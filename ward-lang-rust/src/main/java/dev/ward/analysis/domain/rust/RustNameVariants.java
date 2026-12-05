package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;

/** The enum variant name lint: variants named after their enum or sharing an affix. */
final class RustNameVariants {
  private static final String IDENTIFIER = "identifier";
  private static final int VARIANT_THRESHOLD = 3;

  private RustNameVariants() {}

  static void variants(
      final SyntaxNode vis,
      final SyntaxNode definition,
      final boolean exported,
      final List<Span> found
  ) {
    if (exported || !"enumeration".equals(definition.kind())) {
      return;
    }
    final List<SyntaxNode> variants = RustTrees.all(definition, "enumItem").stream()
        .map(variant -> RustTrees.child(variant, IDENTIFIER))
        .toList();
    if (variants.size() < VARIANT_THRESHOLD) {
      return;
    }
    final String item = RustNameCheck.name(definition);
    final List<String> names = variants.stream().map(RustTrees::name).toList();
    for (final SyntaxNode variant : variants) {
      final String text = RustTrees.name(variant);
      if (startsWithName(item, text) || endsWithName(item, text)) {
        found.add(variant.span());
      }
    }
    if (commonAffix(names)) {
      found.add(vis.span());
    }
  }

  private static boolean startsWithName(final String item, final String variant) {
    return variant.length() > item.length() + 1 && variant.startsWith(item)
        && !Character.isLowerCase(variant.charAt(item.length()))
        && !Character.isDigit(variant.charAt(item.length() + 1));
  }

  private static boolean endsWithName(final String item, final String variant) {
    return variant.endsWith(item) && (variant.length() == item.length()
        || !Character.isUpperCase(variant.charAt(variant.length() - item.length() - 1)));
  }

  private static boolean commonAffix(final List<String> names) {
    final List<List<String>> splits = names.stream().map(RustNameWords::camelWords).toList();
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
    final int cut = pre;
    final boolean prefix = cut > 0 && !String.join("", first.subList(0, cut)).matches("_*")
        && splits.stream().allMatch(words -> hasLowercase(words.subList(cut, words.size())));
    return prefix || post > 0;
  }

  private static boolean hasLowercase(final List<String> words) {
    return words.stream().anyMatch(word -> word.chars().anyMatch(Character::isLowerCase));
  }
}
