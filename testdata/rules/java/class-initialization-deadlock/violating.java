class Foo {
  public static final Bar INSTANCE = new Bar();

  public static class Bar extends Foo {}
}

class Late {
  static class Child extends Late {}

  static final Child SHARED = new Child();
}

class Shared {
  public static final Shared INSTANCE = new Impl();

  private static class Impl extends Shared {}

  static class Factory {
    Shared make() {
      return new Impl();
    }
  }
}
