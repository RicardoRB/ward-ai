class Violating {
  record Box<T>(T item) {}

  boolean run(Object value) {
    return value instanceof Box<String>(String text);
  }
}
