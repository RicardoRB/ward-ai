package dev.ward.analysis.frontend.antlr.flow;

import dev.ward.analysis.frontend.antlr.javascript.JavaScriptLexer;
import java.util.Set;
import java.util.logging.Logger;

/**
 * Blanks the Flow type syntax of a {@code .js} file that carries an {@code @flow} pragma, so the
 * JavaScript parser reads the values. Every removed character becomes a space and line breaks stay,
 * so no offset, line or column of the remaining code moves.
 *
 * <p>The stripper reads the tokens once. A bracket stack tells a parameter list, a parenthesized
 * cast, a class body and an object apart, and {@link FlowTypes} finds where each type ends. Flow
 * syntax it does not know is left in place, and the parser then reports it as a syntax error.
 */
public final class FlowStripper {
  private static final Logger LOG = Logger.getLogger(FlowStripper.class.getName());
  private static final String COMPONENT = "component";
  private static final String HOOK = "hook";
  private static final String ENUM = "enum";
  private static final String MATCH = "match";
  private static final String COMPONENT_AS_FUNCTION = "function ";

  private static final Set<String> STATEMENT_WORDS =
      Set.of("type", "opaque", "interface", "declare", "export", "import", COMPONENT, HOOK, ENUM);

  private final FlowTokens tokens;
  private final FlowStatements statements;
  private final FlowState state = new FlowState();
  private final FlowBlanker blanker;
  private final FlowBrackets brackets;
  private final FlowMarks marks;
  private final FlowWords words;
  private final FlowImportSpecifiers imports;
  private final FlowMatches matches;
  private final FlowEnums enums;

  private FlowStripper(final String text) {
    this.tokens = FlowTokens.of(text);
    final FlowTypes types = new FlowTypes(tokens);
    this.statements = new FlowStatements(tokens, types);
    this.blanker = new FlowBlanker(text, tokens);
    this.brackets = new FlowBrackets(tokens, types, state, blanker);
    this.marks = new FlowMarks(tokens, types, state, blanker);
    this.words = new FlowWords(tokens, types, state, blanker);
    this.imports = new FlowImportSpecifiers(tokens, blanker);
    this.matches = new FlowMatches(tokens, blanker);
    this.enums = new FlowEnums(tokens, blanker);
  }

  /**
   * Tells whether the header comments of a file hold an {@code @flow} pragma, which is how Flow
   * itself decides to check a file.
   *
   * @param text the source text
   * @return {@code true} if a comment before the first code carries {@code @flow}
   */
  public static boolean marked(final String text) {
    return FlowPragma.marked(text);
  }

  /**
   * Returns the text with its Flow type syntax blanked, or the text itself when it is not marked
   * {@code @flow}.
   *
   * @param text the source text
   * @return text of the same length, with the same line breaks
   */
  public static String strip(final String text) {
    return marked(text) ? stripAlways(text) : text;
  }

  /**
   * Returns the text with its Flow type syntax blanked, marked {@code @flow} or not. The caller
   * decides when a file without the pragma is read as Flow.
   *
   * @param text the source text
   * @return text of the same length, with the same line breaks
   */
  public static String stripAlways(final String text) {
    LOG.finer("stripping Flow type syntax");
    final FlowStripper stripper = new FlowStripper(text);
    stripper.run();
    return stripper.blanker.result();
  }

  private void run() {
    int at = 0;
    while (at < tokens.size()) {
      at = step(matches.jump(at));
    }
  }

  private int step(final int at) {
    if (STATEMENT_WORDS.contains(tokens.text(at)) && startsStatement(at)) {
      final int next = statementAt(at);
      if (next > 0) {
        return next;
      }
    }
    if (state.headers().headerPending() && !continuesHeader(at)) {
      state.headers().headerPending(false);
    }
    if (tokens.isText(at, MATCH)) {
      final boolean inClass = state.frames().top().kind() == FlowFrame.Kind.CLASS;
      final int next = matches.rewrite(at, startsStatement(at), inClass);
      if (next > 0) {
        return next;
      }
    }
    final int type = tokens.type(at);
    if (FlowTokens.OPENERS.contains(type)) {
      return brackets.open(at);
    }
    if (FlowTokens.CLOSERS.contains(type)) {
      return brackets.close(at);
    }
    return token(at, type);
  }

  private int token(final int at, final int type) {
    return switch (type) {
      case JavaScriptLexer.Colon -> marks.colon(at);
      case JavaScriptLexer.QuestionMark -> marks.question(at);
      case JavaScriptLexer.LessThan -> marks.lessThan(at);
      case JavaScriptLexer.As -> marks.as(at);
      case JavaScriptLexer.Plus, JavaScriptLexer.Minus -> marks.variance(at);
      case JavaScriptLexer.Comma, JavaScriptLexer.SemiColon -> marks.separator(at);
      default -> words.word(at);
    };
  }

  private boolean continuesHeader(final int at) {
    return tokens.word(at)
        || tokens.is(at, JavaScriptLexer.Multiply)
        || tokens.is(at, JavaScriptLexer.LessThan)
        || tokens.is(at, JavaScriptLexer.OpenParen);
  }

  private boolean startsStatement(final int at) {
    final int previous = blanker.previous(at);
    if (previous < 0) {
      return true;
    }
    final int type = tokens.type(previous);
    return (tokens.isText(at, COMPONENT) || tokens.isText(at, HOOK)) && afterExport(previous)
        || tokens.isText(at, ENUM) && tokens.is(previous, JavaScriptLexer.Export)
        || type == JavaScriptLexer.SemiColon
        || type == JavaScriptLexer.OpenBrace
        || type == JavaScriptLexer.CloseBrace
        || tokens.at(at).line() > tokens.at(previous).line();
  }

  /** {@code export component} and {@code export default component}. */
  private boolean afterExport(final int previous) {
    return tokens.is(previous, JavaScriptLexer.Export)
        || tokens.is(previous, JavaScriptLexer.Default)
        && tokens.is(previous - 1, JavaScriptLexer.Export);
  }

  private int statementAt(final int at) {
    if (statements.isComponent(at)) {
      blanker.overwrite(tokens.at(at).start(), COMPONENT_AS_FUNCTION);
      state.headers().headerPending(true);
      state.headers().componentPending(true);
      return at + 1;
    }
    if (statements.isHook(at)) {
      state.headers().headerPending(true);
      return at + 1;
    }
    if (enums.isEnum(at)) {
      final int rewritten = enums.rewrite(at);
      if (rewritten > 0) {
        return rewritten;
      }
    }
    final int end = statements.statement(at);
    if (end > 0) {
      blanker.blank(at, end);
      return end;
    }
    if (tokens.isText(at, "import")) {
      imports.blank(at);
    }
    return -1;
  }
}
