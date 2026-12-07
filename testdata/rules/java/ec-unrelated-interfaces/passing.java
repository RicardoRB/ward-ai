// passes
final class Check {
  boolean test(A left, B right) {
    return left.equals(right);
  }
}

interface A {}
interface B extends A {}
