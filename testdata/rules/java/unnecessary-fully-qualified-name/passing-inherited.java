class Base {
  static class Class {}
}

class Child extends Base {
  java.lang.Class<?> type;

  static class Deeper {
    java.lang.Class<?> other;
  }
}
