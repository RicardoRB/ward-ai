import com.sun.source.tree.LambdaExpressionTree;
import com.sun.source.tree.Tree;

class Kinds {
  boolean lambda(Tree tree) {
    return tree instanceof LambdaExpressionTree;
  }

  boolean same(Tree first, Tree second) {
    return first.getKind() == second.getKind();
  }
}

final class QuotedKind {
  // tree.getKind() == Tree.Kind.CLASS
  private String quoted = "tree.getKind() == Tree.Kind.CLASS";
}

class OwnType {
  boolean plus(Tree tree) {
    return tree.getKind() == Tree.Kind.PLUS;
  }
}
