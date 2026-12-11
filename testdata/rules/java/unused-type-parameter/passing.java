package demo;

class Base {
  <T> void fill(T value) {}
}

final class Box<T> extends Base {
  // class Box<T> { int size; }
  static final String TEXT = "class Box<T> { int size; }";

  T item;

  <U> void run(U value) {}

  @Override
  <T> void fill(T value) {}
}
