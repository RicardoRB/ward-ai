class Foo {
  public static final Bar INSTANCE = new Bar();

  public static class Bar extends Foo {}
}

class Late {
  static class Child extends Late {}

  static final Child SHARED = new Child();
}
