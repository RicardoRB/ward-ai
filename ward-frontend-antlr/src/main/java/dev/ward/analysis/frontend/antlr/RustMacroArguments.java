package dev.ward.analysis.frontend.antlr;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.frontend.antlr.rust.RustParser;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Optional;
import java.util.Set;
import java.util.logging.Logger;
import org.antlr.v4.runtime.BailErrorStrategy;
import org.antlr.v4.runtime.CommonToken;
import org.antlr.v4.runtime.CommonTokenStream;
import org.antlr.v4.runtime.ListTokenSource;
import org.antlr.v4.runtime.Parser;
import org.antlr.v4.runtime.ParserRuleContext;
import org.antlr.v4.runtime.Token;
import org.antlr.v4.runtime.TokenStream;
import org.antlr.v4.runtime.misc.ParseCancellationException;

/**
 * Shows the expressions inside the arguments of a well-known std macro. The grammar keeps the
 * arguments of every macro call as tokens, so a rule on calls would not see {@code
 * String::from("")} in {@code vec![String::from("")]}. For a call of a macro whose arguments are
 * expressions ({@code format!}, {@code vec!}, {@code assert_eq!} and the like), the tokens between
 * the delimiters are parsed again as an expression list, and the expression nodes replace the
 * token nodes between the delimiters. The leaves are the same tokens in the same order, so the text
 * of the call does not change, and the tokens are copies, so the nodes keep their position in the
 * file. A call whose arguments do not parse as expressions keeps its tokens.
 */
final class RustMacroArguments implements ChildRewriter {
  private static final Logger LOG = Logger.getLogger(RustMacroArguments.class.getName());

  /** The macros of std whose arguments are expressions. */
  private static final Set<String> NAMES =
      Set.of(
          "assert",
          "assert_eq",
          "assert_ne",
          "debug_assert",
          "debug_assert_eq",
          "debug_assert_ne",
          "dbg",
          "eprint",
          "eprintln",
          "format",
          "format_args",
          "panic",
          "print",
          "println",
          "todo",
          "unimplemented",
          "unreachable",
          "vec",
          "write",
          "writeln"
      );

  @Override
  public List<SyntaxNode> rewrite(
      final ParserRuleContext context,
      final Parser parser,
      final List<SyntaxNode> children
  ) {
    final ParserRuleContext call = callOf(context);
    if (call == null || call.getStop() == null) {
      return children;
    }
    final List<Token> tokens = callTokens(call, parser.getTokenStream());
    final int bang = indexOf(tokens, RustParser.NOT);
    if (bang < 1 || !NAMES.contains(tokens.get(bang - 1).getText())) {
      return children;
    }
    final Token open = call == context ? tokens.get(bang + 1) : context.getStart();
    final Token close = call == context ? closing(tokens) : context.getStop();
    final List<Token> inner = between(parser.getTokenStream(), open, close);
    final Optional<List<SyntaxNode>> parsed = inner.isEmpty() ? Optional.empty() : parse(inner);
    return parsed.map(nodes -> splice(children, nodes, open, close)).orElse(children);
  }

  /** The macro call that {@code context} is, or holds the delimited tokens of. */
  private static ParserRuleContext callOf(final ParserRuleContext context) {
    if (context instanceof RustParser.MacroInvocationSemiContext) {
      return context;
    }
    final boolean arguments =
        context instanceof RustParser.DelimTokenTreeContext
            && context.getParent() instanceof RustParser.MacroInvocationContext;
    return arguments ? (ParserRuleContext)context.getParent() : null;
  }

  /** The tokens of the call that the parser does not skip, as the parser read them. */
  private static List<Token> callTokens(final ParserRuleContext call, final TokenStream stream) {
    final List<Token> all = new ArrayList<>();
    for (int i = call.getStart().getTokenIndex(); i <= call.getStop().getTokenIndex(); i++) {
      if (stream.get(i).getChannel() == Token.DEFAULT_CHANNEL) {
        all.add(stream.get(i));
      }
    }
    return all;
  }

  /** The delimiter that closes a statement macro: the last token, or the one before the {@code ;}. */
  private static Token closing(final List<Token> tokens) {
    final Token last = tokens.get(tokens.size() - 1);
    return last.getType() == RustParser.SEMI ? tokens.get(tokens.size() - 2) : last;
  }

  private static int indexOf(final List<Token> tokens, final int type) {
    for (int i = 0; i < tokens.size(); i++) {
      if (tokens.get(i).getType() == type) {
        return i;
      }
    }
    return -1;
  }

  private static List<Token> between(
      final TokenStream stream,
      final Token open,
      final Token close
  ) {
    final List<Token> inner = new ArrayList<>();
    for (int i = open.getTokenIndex() + 1; i < close.getTokenIndex(); i++) {
      if (stream.get(i).getChannel() == Token.DEFAULT_CHANNEL) {
        inner.add(stream.get(i));
      }
    }
    return inner;
  }

  /**
   * Parses the tokens as macro arguments. The tokens are copied because a token stream numbers the
   * tokens it reads, and the stream of the file still reads these.
   */
  private Optional<List<SyntaxNode>> parse(final List<Token> inner) {
    final List<Token> copies = new ArrayList<>(inner.size());
    inner.forEach(token -> copies.add(new CommonToken(token)));
    final RustParser parser = new RustParser(new CommonTokenStream(new ListTokenSource(copies)));
    SharedPrediction.prepare(parser);
    parser.removeErrorListeners();
    parser.setErrorHandler(new BailErrorStrategy());
    try {
      final ParserRuleContext root = parser.macroArguments();
      if (parser.getTokenStream().LA(1) != Token.EOF) {
        return Optional.empty();
      }
      return Optional.of(SyntaxTreeMapper.map(root, parser, this).children());
    } catch (ParseCancellationException notExpressions) {
      LOG.finer(() -> "macro arguments are not expressions");
      return Optional.empty();
    }
  }

  /**
   * The nodes up to the opening delimiter, the expression nodes with the comments that were among
   * the tokens, and the nodes from the closing delimiter.
   */
  private static List<SyntaxNode> splice(
      final List<SyntaxNode> children,
      final List<SyntaxNode> expressions,
      final Token open,
      final Token close
  ) {
    final List<SyntaxNode> result = new ArrayList<>();
    final List<SyntaxNode> inside = new ArrayList<>(expressions);
    for (final SyntaxNode child : children) {
      if (child.span().startOffset() <= open.getStartIndex()) {
        result.add(child);
      } else if (child.span().startOffset() < close.getStartIndex()) {
        comments(child, inside);
      }
    }
    inside.sort(Comparator.comparingInt(node -> node.span().startOffset()));
    result.addAll(inside);
    children.stream()
        .filter(child -> child.span().startOffset() >= close.getStartIndex())
        .forEach(result::add);
    return result;
  }

  private static void comments(final SyntaxNode node, final List<SyntaxNode> out) {
    if (SyntaxTreeMapper.COMMENT_KIND.equals(node.kind())) {
      out.add(node);
    }
    node.children().forEach(child -> comments(child, out));
  }
}
