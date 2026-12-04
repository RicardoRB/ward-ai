package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Reports {@code while let Some(x) = it.next() { .. }} where {@code it} is a name that the
 * function binds once, to an iterator that the source states (a parameter typed as an iterator, or
 * a {@code let} initialised by a call that only std iterators answer to), and the body never
 * mentions {@code it}: a {@code for} loop does the same.
 */
public final class RustWhileLetIteratorCheck extends RustSyntaxCheck {
  private static final Pattern NEXT = Pattern.compile("^(\\w+)\\.next\\(\\)$");
  private static final Pattern SOME = Pattern.compile("^Some\\(.+\\)$");
  private static final Pattern ITERATOR_TYPE =
      Pattern.compile(
          "^(?:&mut)?(?:(?:impl|dyn)(?:DoubleEnded|ExactSize)?Iterator\\b.*"
              + "|(?:(?:std|core)::)?(?:\\w+::)*(?:IntoIter|Iter|IterMut|Chars|Bytes|CharIndices|"
              + "Lines|Peekable|Enumerate|Skip|Take|Rev|Zip)(?:<.*)?)$"
      );
  private static final Pattern ITERATOR_CALL =
      Pattern.compile(
          "\\.(?:iter|iter_mut|into_iter|chars|bytes|char_indices|lines|split_whitespace|peekable|"
              + "enumerate|rev|skip|take|zip|windows|chunks)\\((?:[^()]++|\\([^()]*+\\))*+\\)$"
      );

  /** Creates the check with the message of each finding. */
  public RustWhileLetIteratorCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root)
        .filter(node -> RustLoops.WHILE.equals(node.kind()))
        .filter(loop -> iterates(root, loop))
        .map(SyntaxNode::span)
        .toList();
  }

  private static boolean iterates(final SyntaxNode root, final SyntaxNode loop) {
    final SyntaxNode condition = RustTrees.child(loop, RustKinds.EXPRESSION);
    final SyntaxNode pattern = condition == null ? null : RustTrees.child(
        condition,
        RustKinds.PATTERN
    );
    final SyntaxNode source = condition == null ? null : RustTrees.child(
        condition,
        RustKinds.EXPRESSION
    );
    final SyntaxNode body = RustTrees.child(loop, RustKinds.BLOCK);
    if (pattern == null || source == null || body == null) {
      return false;
    }
    final Matcher next = NEXT.matcher(RustTrees.text(source));
    if (!next.matches() || !SOME.matcher(RustTrees.text(pattern)).matches()) {
      return false;
    }
    final String name = next.group(1);
    final SyntaxNode function = RustLoops.enclosingFunction(root, loop);
    return function != null
        && RustNames.mentions(body, name) == 0
        && new RustLoopBindings(function).only(name).filter(
            RustWhileLetIteratorCheck::iterator
        ).isPresent();
  }

  private static boolean iterator(final RustLoopBindings.Binding binding) {
    if (binding.init() != null) {
      return ITERATOR_CALL.matcher(RustTrees.text(binding.init())).find();
    }
    return ITERATOR_TYPE.matcher(binding.type()).matches();
  }
}
