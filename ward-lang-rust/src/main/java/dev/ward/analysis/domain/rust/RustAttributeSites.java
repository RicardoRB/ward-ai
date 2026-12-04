package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** The outer attributes that a node carries, which the attribute checks compare. */
final class RustAttributeSites {
  private static final String ATTRIBUTE = "outerAttribute";
  private static final Pattern NAME = Pattern.compile("^#\\[(?:unsafe\\()?([A-Za-z_][\\w:]*)");

  private RustAttributeSites() {}

  /** An attribute with the name it applies, such as {@code repr}, and its source text. */
  record Attribute(String name, SyntaxNode node) {
    /** The text of the attribute without spaces, such as {@code #[repr(C)]}. */
    String text() {
      return RustTrees.text(node);
    }
  }

  /** The outer attributes written directly on {@code owner}, in source order. */
  static List<Attribute> of(final SyntaxNode owner) {
    return RustTrees.children(owner, ATTRIBUTE).stream()
        .map(node -> new Attribute(nameOf(node), node))
        .toList();
  }

  private static String nameOf(final SyntaxNode attribute) {
    final Matcher matcher = NAME.matcher(RustTrees.text(attribute));
    return matcher.find() ? matcher.group(1) : "";
  }
}
