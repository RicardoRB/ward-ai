package dev.ward.analysis.frontend.antlr.swift;

import java.util.Set;
import org.antlr.v4.runtime.CharStream;
import org.antlr.v4.runtime.Token;
import org.antlr.v4.runtime.TokenStream;

/** Contextual keywords of the Swift grammar: words that are keywords only in one position. */
final class SwiftContextualKeywords {
  /** Words that are keywords only where a type starts, so they stay identifiers elsewhere. */
  private static final Set<String> CONTEXTUAL_TYPE_KEYWORDS =
      Set.of("any", "some", "borrowing", "consuming", "sending", "each", "isolated");

  /** Words that are prefix operators only before an operand, so they stay identifiers elsewhere. */
  private static final Set<String> CONTEXTUAL_OPERATOR_WORDS = Set.of("consume", "each");

  private SwiftContextualKeywords() {}

  /** Whether the next token is a contextual keyword that can start a type. */
  static boolean isContextualTypeKeyword(final TokenStream tokens) {
    return CONTEXTUAL_TYPE_KEYWORDS.contains(tokens.LT(1).getText());
  }

  /**
   * Whether the next token is {@code consume} or {@code each} applied to an operand on the same
   * statement.
   */
  static boolean isContextualOperator(final TokenStream tokens) {
    final String text = tokens.LT(1).getText();
    final boolean operatorWord = CONTEXTUAL_OPERATOR_WORDS.contains(text);
    final Token next = tokens.LT(2);
    return operatorWord
        && (next.getType() == SwiftLexer.Identifier || "self".equals(next.getText()));
  }

  /**
   * Tells whether spaces and then the start of a name, a parenthesis or a bracket follow on the
   * same line. The lexer asks it after a contextual keyword such as {@code some}.
   */
  static boolean isBeforeName(final CharStream input) {
    int ahead = 1;
    while (input.LA(ahead) == ' ' || input.LA(ahead) == '\t') {
      ahead++;
    }
    final int next = input.LA(ahead);
    final boolean nameStart = Character.isLetter(next) || next == '_' || next == '`';
    final boolean spaced = ahead > 1;
    return spaced && (nameStart || next == '(' || next == '[') || next == '(' && ahead == 1;
  }

  /**
   * Whether a number that starts at the next character follows a member dot, as in {@code t.0.1}
   * or {@code \.0.1}: its fraction is the next tuple index, not part of a floating-point literal.
   * A dot that ends a range operator ({@code 1...0.5}) does not count.
   */
  static boolean isAfterMemberDot(final CharStream input) {
    return input.LA(-1) == '.' && input.LA(-2) != '.';
  }
}
