// passes
final class Check {
  boolean test(A left, B right) {
    return left == right;
  }
}

interface B {}
interface A extends B {}
