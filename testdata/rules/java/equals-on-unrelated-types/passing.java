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
