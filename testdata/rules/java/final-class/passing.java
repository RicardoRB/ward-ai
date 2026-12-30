class Parent {
  private Parent() {
  }

  static class Child extends Parent {
  }
}

final class Sealed {
  private Sealed() {
  }
}

class Constants {
  static class Base {
    private Base() {
    }
  }

  static class Generic<T> {
    private Generic() {
    }
  }

  static final Base FIRST = new Base() {};
  static final Object SECOND = new Constants.Generic<String>() {};
}
