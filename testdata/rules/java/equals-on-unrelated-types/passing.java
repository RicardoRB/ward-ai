class A {
  boolean f(String name, String other, Object any) {

    boolean same = name.equals(other);
    boolean unknown = name.equals(any);
    return same && unknown;
  }
}

class Classes {
  boolean same(Class<?> type) {
    return type.equals(Boolean.TYPE) || Void.class.equals(type) || Integer.class.equals(type);
  }
}

class Denials {
  void denied(String name, Integer count) {
    assertFalse(name.equals(count));
    assertTrue(!name.equals(count));
    assertNotEquals(true, name.equals(count));
    assertThat(name.equals(count)).isFalse();
  }
}

abstract class Id {
  private int value;

  @Override
  public boolean equals(Object other) {
    return other instanceof Id && ((Id) other).value == value;
  }
}

final class UserId extends Id {}

final class OrderId extends Id {}

final class Meters {
  private int length;

  @Override
  public boolean equals(Object other) {
    if (other instanceof Feet) {
      return ((Feet) other).length * 3 == length * 10;
    }
    return other instanceof Meters && ((Meters) other).length == length;
  }
}

final class Feet {
  int length;
}

class Accepted {
  boolean inherited(UserId user, OrderId order) {
    return user.equals(order);
  }

  boolean tested(Meters meters, Feet feet) {
    return meters.equals(feet);
  }
}
