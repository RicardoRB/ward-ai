package dev.ward.analysis.frontend.antlr.flow;

import dev.ward.analysis.frontend.antlr.javascript.JavaScriptLexer;
import java.util.logging.Logger;

/**
 * Rewrites a Flow {@code enum} declaration into {@code var Name = {}} of the same length, so the
 * name stays a binding that the code after it reads, and the members, which only Flow checks, are
 * blanked.
 */
final class FlowEnums {
  private static final Logger LOG = Logger.getLogger(FlowEnums.class.getName());
  private static final int NONE = -1;
  private static final String KEYWORD = "enum";
  private static final String VAR = "var ";

  private final FlowTokens tokens;
  private final FlowBlanker blanker;

  FlowEnums(final FlowTokens tokens, final FlowBlanker blanker) {
    this.tokens = tokens;
    this.blanker = blanker;
  }

  /** Tells whether {@code enum Name} followed by a body or by {@code of Type} starts at {@code at}. */
  boolean isEnum(final int at) {
    if (!tokens.isText(at, KEYWORD) || !tokens.word(at + 1) || !tokens.sameLine(at, at + 1)) {
      return false;
    }
    final int afterName = at + 2;
    return tokens.is(afterName, JavaScriptLexer.OpenBrace)
        || tokens.isText(afterName, "of") && tokens.word(afterName + 1);
  }

  /**
   * Rewrites the enum that starts at {@code at}.
   *
   * @param at the index of the {@code enum} word
   * @return the index after the declaration, or -1 when it has no body
   */
  int rewrite(final int at) {
    final int open = tokens.isText(at + 2, "of") ? at + 4 : at + 2;
    final int close = tokens.is(open, JavaScriptLexer.OpenBrace) ? tokens.partner(open) : NONE;
    if (close < 0) {
      return NONE;
    }
    LOG.finer("rewriting a Flow enum");
    blanker.blank(at + 2, open);
    blanker.blank(open + 1, close);
    final int brace = tokens.at(open).start();
    if (blanker.isBlank(brace - 1)) {
      blanker.overwrite(tokens.at(at).start(), VAR);
      blanker.overwrite(brace - 1, "=");
    } else {
      blanker.blank(at, open);
    }
    return close + 1;
  }
}
