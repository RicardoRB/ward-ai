package dev.ward.analysis.frontend.antlr.flow;

import dev.ward.analysis.frontend.antlr.javascript.JavaScriptLexer;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.logging.Logger;

/**
 * Rewrites Flow {@code match} expressions and statements into JavaScript of the same length. The
 * patterns and guards of the arms are blanked, because they bind and test but run nothing; the
 * scrutinee and the arm bodies stay, so the parser still reads their calls and names.
 *
 * <p>A {@code match} expression becomes an array literal of the scrutinee and the arm values, and
 * a {@code match} statement becomes an {@code if} over the scrutinee whose block holds one labelled
 * block per arm.
 */
final class FlowMatches {
  private static final Logger LOG = Logger.getLogger(FlowMatches.class.getName());
  private static final int NONE = -1;
  private static final String KEYWORD = "match";
  private static final String IF_HEADER = "if   ";
  private static final String ARRAY_OPEN = "[    ";
  private static final String LABEL = "_";

  /** Words that start a statement, so a block after {@code match(x)} is not a list of arms. */
  private static final Set<String> STATEMENT_WORDS =
      Set.of(
          "return",
          "throw",
          "if",
          "for",
          "while",
          "do",
          "switch",
          "try",
          "break",
          "continue",
          "function",
          "class",
          "async",
          "await",
          "yield",
          "new",
          "delete",
          "import",
          "export",
          "debugger"
      );

  private final FlowTokens tokens;
  private final FlowBlanker blanker;
  private final Map<Integer, Integer> jumps = new HashMap<>();

  /**
   * One arm of a match.
   *
   * @param pattern the index of the first token of the pattern
   * @param arrow the index of the {@code =>}
   * @param bodyEnd the index after the body
   */
  private record Arm(int pattern, int arrow, int bodyEnd) {}

  FlowMatches(final FlowTokens tokens, final FlowBlanker blanker) {
    this.tokens = tokens;
    this.blanker = blanker;
  }

  /** The index to continue the scan at when the tokens at {@code from} were blanked ahead. */
  int jump(final int from) {
    return jumps.getOrDefault(from, from);
  }

  /**
   * Rewrites the match that starts at {@code at}, if there is one.
   *
   * @param at the index of the {@code match} word
   * @param statement {@code true} when the match starts a statement
   * @param inClass {@code true} when the match is directly inside a class body
   * @return the index to continue the scan at, or -1 when the tokens are not a match
   */
  int rewrite(final int at, final boolean statement, final boolean inClass) {
    if (!startsMatch(at, inClass)) {
      return NONE;
    }
    final int open = tokens.partner(at + 1) + 1;
    final int close = tokens.is(open, JavaScriptLexer.OpenBrace) ? tokens.partner(open) : NONE;
    if (close < 0) {
      return NONE;
    }
    final List<Arm> arms = arms(open, close);
    if (arms.isEmpty()) {
      return NONE;
    }
    LOG.finer("rewriting a Flow match");
    if (statement && tokens.is(arms.get(0).arrow() + 1, JavaScriptLexer.OpenBrace)) {
      asStatement(at, arms);
    } else {
      asExpression(at, open, close, arms);
    }
    arms.forEach(arm -> jumps.put(arm.pattern(), arm.arrow() + 1));
    return at + 1;
  }

  /** Whether {@code match (} starts at {@code at} and is not a member or method named match. */
  private boolean startsMatch(final int at, final boolean inClass) {
    final int previous = blanker.previous(at);
    final boolean member =
        tokens.is(previous, JavaScriptLexer.Dot)
            || tokens.is(previous, JavaScriptLexer.Function_)
            || inClass;
    return tokens.isText(at, KEYWORD) && tokens.is(at + 1, JavaScriptLexer.OpenParen) && !member;
  }

  private void asStatement(final int at, final List<Arm> arms) {
    blanker.overwrite(tokens.at(at).start(), IF_HEADER);
    for (final Arm arm : arms) {
      blanker.blank(arm.pattern(), arm.arrow() + 1);
      blanker.overwrite(tokens.at(arm.pattern()).start(), LABEL);
      blanker.overwrite(tokens.at(arm.arrow()).start(), ":");
      if (tokens.is(arm.bodyEnd(), JavaScriptLexer.Comma)) {
        blanker.blank(arm.bodyEnd(), arm.bodyEnd() + 1);
      }
    }
  }

  private void asExpression(final int at, final int open, final int close, final List<Arm> arms) {
    blanker.overwrite(tokens.at(at).start(), ARRAY_OPEN);
    blanker.overwrite(tokens.at(open).start(), ",");
    blanker.overwrite(tokens.at(close).start(), "]");
    for (final Arm arm : arms) {
      blanker.blank(arm.pattern(), arm.arrow() + 1);
    }
  }

  /** The arms between the braces, or none when the tokens do not read as arms. */
  private List<Arm> arms(final int open, final int close) {
    final List<Arm> arms = new ArrayList<>();
    int index = open + 1;
    while (index < close) {
      final int arrow = arrow(index, close);
      if (arrow < 0 || startsStatement(index)) {
        return List.of();
      }
      final int end = bodyEnd(arrow + 1, close);
      arms.add(new Arm(index, arrow, end));
      index = tokens.is(end, JavaScriptLexer.Comma) ? end + 1 : end;
    }
    return arms;
  }

  private boolean startsStatement(final int index) {
    return STATEMENT_WORDS.contains(tokens.text(index));
  }

  /** The index of the {@code =>} that ends the pattern at {@code from}, or -1. */
  private int arrow(final int from, final int close) {
    int index = from;
    while (index < close && !tokens.is(index, JavaScriptLexer.ARROW)) {
      index = next(index);
    }
    return index > from && index < close ? index : NONE;
  }

  /** The index after a body: a block, or an expression up to a comma. */
  private int bodyEnd(final int from, final int close) {
    if (tokens.is(from, JavaScriptLexer.OpenBrace) && tokens.partner(from) > from) {
      return tokens.partner(from) + 1;
    }
    int index = from;
    while (index < close && !tokens.is(index, JavaScriptLexer.Comma)) {
      index = next(index);
    }
    return index;
  }

  private int next(final int index) {
    final int partner = tokens.partner(index);
    return partner > index ? partner + 1 : index + 1;
  }
}
