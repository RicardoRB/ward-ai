package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;

/** Reads where a name is mentioned in the syntax of a Rust function, macros included. */
final class RustNames {
  private static final String TEXT = "text";
  private static final String QUOTE = "\"";

  private RustNames() {}

  /**
   * How often {@code name} is spelled at or below {@code node}: as an identifier, as a token of a
   * macro, or as the start of an inline format argument such as {@code {name}}. A field or method
   * with the same name counts too, so the answer errs towards a mention.
   */
  static int mentions(final SyntaxNode node, final String name) {
    if (node.children().isEmpty()) {
      final String text = node.fields().getOrDefault(TEXT, "");
      final boolean inline = text.startsWith(QUOTE) && text.contains("{" + name);
      return text.equals(name) || inline ? 1 : 0;
    }
    return node.children().stream().mapToInt(child -> mentions(child, name)).sum();
  }

  /** Whether {@code text} is exactly one identifier, and not the wildcard {@code _}. */
  static boolean isPlainName(final String text) {
    return text.matches("[A-Za-z_]\\w*") && !"_".equals(text);
  }
}
