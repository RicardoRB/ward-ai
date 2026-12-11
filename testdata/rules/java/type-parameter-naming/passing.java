package demo;

final class Box<T> {
  // <value> is a bad name for a type parameter
  static final String TEXT = "<value>";

  <E extends Number> E first(E[] items) {
    return items[0];
  }

  <T2> T2 second(T2 item) {
    return item;
  }

  <RequestT> RequestT third(RequestT item) {
    return item;
  }
}
