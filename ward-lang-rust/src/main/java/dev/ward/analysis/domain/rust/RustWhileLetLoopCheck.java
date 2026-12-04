package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.regex.Pattern;

/**
 * Reports a {@code loop} that opens by matching a value and breaking when it does not match: the
 * first statement is {@code let x = match v { Some(x) => x, None => break };}, {@code let Some(x) =
 * v else { break };}, or the whole body is {@code if let Some(x) = v { .. } else { break }}. A
 * {@code while let} loop says the same.
 */
public final class RustWhileLetLoopCheck extends RustSyntaxCheck {
  private static final String BREAK = "(?:break|\\{break;?\\})";
  private static final String VARIANT = "(?:Some|Ok|Err)";
  private static final Pattern MATCH_FIRST =
      Pattern.compile(
          "^let(?:mut)?\\w+(?::[^=;{}]+)?=match[^{}]+\\{VARIANT\\((\\w+)\\)=>\\1,(?:None|_)=>BREAK,?\\};$"
              .replace("VARIANT", VARIANT)
              .replace("BREAK", BREAK)
      );
  private static final Pattern MATCH_LAST =
      Pattern.compile(
          "^let(?:mut)?\\w+(?::[^=;{}]+)?=match[^{}]+\\{(?:None|_)=>BREAK,VARIANT\\((\\w+)\\)=>\\1,?\\};$"
              .replace("VARIANT", VARIANT)
              .replace("BREAK", BREAK)
      );
  private static final Pattern LET_ELSE =
      Pattern.compile("^let" + VARIANT + "\\(\\w+\\)=[^{}]+else\\{break;?\\};$");
  private static final Pattern IF_LET = Pattern.compile("^iflet" + VARIANT + "\\(");
  private static final Pattern ELSE_BREAK = Pattern.compile("\\}else\\{break;?\\}$");

  /** Creates the check with the message of each finding. */
  public RustWhileLetLoopCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root)
        .filter(node -> RustLoops.LOOP.equals(node.kind()))
        .filter(RustWhileLetLoopCheck::opensWithMatch)
        .map(SyntaxNode::span)
        .toList();
  }

  private static boolean opensWithMatch(final SyntaxNode loop) {
    final List<SyntaxNode> statements = RustLoops.statements(
        RustTrees.child(loop, RustKinds.BLOCK)
    );
    if (statements.isEmpty()) {
      return false;
    }
    final String first = RustTrees.text(statements.get(0));
    return MATCH_FIRST.matcher(first).matches()
        || MATCH_LAST.matcher(first).matches()
        || LET_ELSE.matcher(first).matches()
        || statements.size() == 1 && ifLetElseBreak(statements.get(0));
  }

  private static boolean ifLetElseBreak(final SyntaxNode statement) {
    final SyntaxNode branch = RustTrees.find(statement, "ifExpression");
    final String text = RustTrees.text(statement);
    return branch != null
        && RustTrees.text(branch).equals(RustLoops.text(statement))
        && IF_LET.matcher(text).find()
        && ELSE_BREAK.matcher(RustLoops.text(statement)).find()
        && RustTrees.child(branch, "ifExpression") == null;
  }
}
