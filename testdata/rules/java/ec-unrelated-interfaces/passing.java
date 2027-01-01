// passes
final class Check {
  boolean test(A left, B right) {
    return left.equals(right);
  }
}

interface A {}
interface B extends A {}

final class Denials {
  void denied(A left, C right) {
    Assert.assertFalse(left.equals(right));
    Assert.assertFalse("never equal", (left.equals(right)));
    Assert.assertTrue(!left.equals(right));
    Assert.assertEquals(false, left.equals(right));
    Assert.assertNotEquals(true, left.equals(right));
    assertThat(left.equals(right)).isFalse();
    assertThat(!left.equals(right)).as("unrelated").isTrue();
  }
}

interface C {}

interface Named {}

interface Stored {}

final class Record implements Named, Stored {}

final class Shared {
  boolean test(Named left, Stored right) {
    return left.equals(right);
  }
}
