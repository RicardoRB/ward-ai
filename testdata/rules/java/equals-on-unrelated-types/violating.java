class A {
  boolean f(String name, Integer count) {
    return name.equals(count);
  }
}

class Claims {
  void claimed(String name, Integer count) {
    assertTrue(name.equals(count));
    assertFalse(!name.equals(count));
    assertEquals(true, name.equals(count));
    boolean same = name.equals(count);
  }
}

abstract class Key {
  @Override
  public boolean equals(Object other) {
    return other != null && getClass() == other.getClass() && other instanceof Key;
  }
}

final class UserKey extends Key {}

final class OrderKey extends Key {}

final class Inches {
  @Override
  public boolean equals(Object other) {
    return other instanceof Inches;
  }
}

class Rejected {
  boolean sameClassOnly(UserKey user, OrderKey order) {
    return user.equals(order);
  }

  boolean ownTypeOnly(Inches inches, Integer count) {
    return inches.equals(count);
  }
}

final class Refusing {
  @Override
  public boolean equals(Object other) {
    if (other instanceof Stranger) {
      return false;
    }
    return other instanceof Refusing;
  }
}

final class Stranger {}

class Refused {
  boolean rejected(Refusing left, Stranger right) {
    return left.equals(right);
  }
}
