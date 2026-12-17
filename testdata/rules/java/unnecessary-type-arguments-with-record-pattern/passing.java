class Passing {
  record Box<T>(T item) {}

  boolean run(Object value, Box<String> box) {
    if (box instanceof Box<String> other) {
      return true;
    }
    return value instanceof Box(String text);
  }
}
