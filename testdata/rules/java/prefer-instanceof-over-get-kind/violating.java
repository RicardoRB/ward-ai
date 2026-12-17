import com.sun.source.tree.Tree;

class Kinds {
  boolean lambda(Tree tree) {
    return tree.getKind() == Tree.Kind.LAMBDA_EXPRESSION;
  }

  boolean notClass(Tree tree) {
    return tree.getKind() != Tree.Kind.CLASS;
  }
}
