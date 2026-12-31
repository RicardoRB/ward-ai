final class Check {
  boolean test(A left, B right) {
    return left.equals(right);
  }
}

interface A {}
interface B {}

final class Claims {
  void claimed(A left, B right) {
    Assert.assertTrue(left.equals(right));
    Assert.assertFalse(!left.equals(right));
    Assert.assertEquals(true, left.equals(right));
    assertThat(left.equals(right)).isTrue();
    Assert.assertFalse(right == null && left.equals(right));
  }
}

interface D {}

interface E {}

abstract class Base implements D, E {}

final class Half implements D {}

final class Apart {
  boolean test(D left, E right) {
    return left.equals(right);
  }
}
