import javax.lang.model.type.TypeMirror;
import javax.lang.model.util.Types;

final class Mirrors {
  boolean same(Types types, TypeMirror left, TypeMirror right) {
    return types.isSameType(left, right);
  }

  boolean sameName(String left, String right) {
    return left.equals(right);
  }
}
