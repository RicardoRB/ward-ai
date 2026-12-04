package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.rule.RuleMatch;
import dev.ward.analysis.domain.rule.check.RuleCheck;
import java.util.ArrayList;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Reports a literal pattern that {@code Regex::new}, {@code RegexBuilder::new}, {@code
 * RegexSet::new} or {@code RegexSetBuilder::new} cannot compile, as Clippy's {@code invalid_regex}
 * does. Only a pattern that the syntax of the {@code regex} crate certainly rejects is reported,
 * see {@link RustRegexSyntax}; a pattern held in a constant or built at run time is left alone, and
 * so is look-around where the file names a crate that supports it.
 */
public final class RustInvalidRegexCheck implements RuleCheck {
  private static final Pattern CONSTRUCTOR =
      Pattern.compile("^(?:\\w+::)*(?:Regex|RegexBuilder|RegexSet|RegexSetBuilder)::new\\(");
  private static final Pattern LEFTOVER = Pattern.compile("^&?\\[?,*]?\\)$");
  private static final Pattern RICHER_CRATES =
      Pattern.compile("fancy_regex|pcre2?|onig|regress|rure");
  private static final List<String> LITERALS =
      List.of(RustKinds.STRING_LITERAL, RustKinds.RAW_STRING_LITERAL);

  private final String message;

  /** Creates the check with the message of each finding. */
  public RustInvalidRegexCheck(final String message) {
    this.message = message;
  }

  @Override
  public List<RuleMatch> matches(final SyntaxNode root) {
    final boolean strict = !RICHER_CRATES.matcher(RustTrees.text(root)).find();
    final List<RuleMatch> found = new ArrayList<>();
    visit(root, strict, found);
    return found.stream().distinct().toList();
  }

  private void visit(final SyntaxNode node, final boolean strict, final List<RuleMatch> found) {
    if (RustKinds.EXPRESSION.equals(node.kind())) {
      literals(node).stream()
          .filter(literal -> broken(literal, strict))
          .map(literal -> new RuleMatch(literal.span(), message, List.of()))
          .forEach(found::add);
    }
    node.children().forEach(child -> visit(child, strict, found));
  }

  /** The literals of a constructor call whose arguments are only literals, else none. */
  private static List<SyntaxNode> literals(final SyntaxNode call) {
    final String text = RustTrees.text(call);
    final Matcher head = CONSTRUCTOR.matcher(text);
    if (!head.find()) {
      return List.of();
    }
    final List<SyntaxNode> literals = new ArrayList<>();
    collect(call, literals);
    String rest = text.substring(head.end());
    for (final SyntaxNode literal : literals) {
      rest = rest.replaceFirst(Pattern.quote(RustTrees.text(literal)), "");
    }
    return !literals.isEmpty() && LEFTOVER.matcher(rest).matches() ? literals : List.of();
  }

  private static void collect(final SyntaxNode node, final List<SyntaxNode> literals) {
    if (LITERALS.contains(node.kind())) {
      literals.add(node);
    }
    node.children().forEach(child -> collect(child, literals));
  }

  private static boolean broken(final SyntaxNode literal, final boolean strict) {
    final String value = RustStringLiterals.value(RustTrees.text(literal));
    return value != null && RustRegexSyntax.invalid(value, strict);
  }
}
