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
