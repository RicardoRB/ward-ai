import javax.lang.model.type.DeclaredType;
import javax.lang.model.type.TypeMirror;

final class Mirrors {
  boolean same(TypeMirror left, TypeMirror right) {
    return left.equals(right);
  }

  boolean differentDeclared(DeclaredType left, TypeMirror right) {
    return !left.equals(right);
  }
}
