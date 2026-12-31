import com.sun.source.tree.Tree;

class Kinds {
  boolean lambda(Tree tree) {
    return tree.getKind() == Tree.Kind.LAMBDA_EXPRESSION;
  }

  boolean notLoop(Tree tree) {
    return tree.getKind() != Tree.Kind.FOR_LOOP;
  }
}

class Labels {
  boolean label(Tree tree) {
    return tree.getKind() == Tree.Kind.CASE;
  }

  boolean bound(Tree tree) {
    return tree.getKind() == Tree.Kind.BINDING_PATTERN;
  }
}
