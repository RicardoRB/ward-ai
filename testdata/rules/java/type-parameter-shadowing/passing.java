package demo;

final class Holder<T> {
  // <T> hides nothing in a static method
  static final String TEXT = "<T> T";

  static <T> T of(T value) {
    return value;
  }

  <U> U map(U value) {
    return value;
  }
}
