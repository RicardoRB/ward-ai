package dev.ward.analysis.domain.rule.check;

import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.HashMap;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * The final fields of a Java file that hold a string literal, or a concatenation of literals, read
 * as the format of a formatting call. A name that the file declares more than once, as a field, a
 * parameter or a local variable, is not read, because the call may mean another declaration.
 */
final class FormatConstants {
  private static final String BODY = "\"((?:[^\"\\\\]|\\\\.)*+)\"";
  private static final Pattern LITERAL = Pattern.compile(BODY);
  private static final Pattern CONCATENATION =
      Pattern.compile("^" + BODY + "(?:\\s*+\\+\\s*+" + BODY + ")*+$");
  private static final String ID = "variableDeclaratorId";
  private static final String FIELD = "fieldDeclaration";
  private static final String DECLARATOR = "variableDeclarator";
  private static final String INITIALIZER = "variableInitializer";
  private static final String FINAL = "final";

  private FormatConstants() {}

  /** Maps the name of each readable constant of the file to the source text of its value. */
  static Map<String, String> of(final SyntaxNode root) {
    final Map<String, Integer> declared = new HashMap<>();
    SyntaxWalk.visits(root, Set.of(ID)).forEach(
        visit -> declared.merge(SyntaxWalk.text(visit.node()), 1, Integer::sum)
    );
    final Map<String, String> constants = new HashMap<>();
    SyntaxWalk.visits(root, Set.of(FIELD)).stream()
        .filter(visit -> JavaNodes.modifiers(visit).contains(FINAL))
        .flatMap(visit -> SyntaxWalk.descendants(visit.node()).stream())
        .filter(node -> DECLARATOR.equals(node.kind()))
        .forEach(declarator -> read(declarator, declared, constants));
    return Map.copyOf(constants);
  }

  private static void read(
      final SyntaxNode declarator,
      final Map<String,
      Integer> declared,
      final Map<String,
      String> constants
  ) {
    final Optional<String> name =
        JavaNodes.kid(declarator, ID).map(SyntaxWalk::text).filter(n -> declared.get(n) == 1);
    final Optional<String> value =
        JavaNodes.kid(declarator, INITIALIZER).flatMap(init -> value(SyntaxWalk.text(init)));
    if (name.isPresent() && value.isPresent()) {
      constants.put(name.get(), value.get());
    }
  }

  /** Returns the source text of a literal or of concatenated literals, without the quotes. */
  static Optional<String> value(final String expression) {
    if (!CONCATENATION.matcher(expression).matches()) {
      return Optional.empty();
    }
    final Matcher literals = LITERAL.matcher(expression);
    final StringBuilder joined = new StringBuilder();
    while (literals.find()) {
      joined.append(literals.group(1));
    }
    return Optional.of(joined.toString());
  }
}
