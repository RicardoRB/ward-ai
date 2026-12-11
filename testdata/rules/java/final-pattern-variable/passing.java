class Passing {
  boolean run(Object value) {
    if (value instanceof final String text) {
      return text.isEmpty();
    }
    if (value instanceof Integer) {
      return true;
    }
    if (value instanceof java.util.Map.Entry) {
      return true;
    }
    return value instanceof final java.util.List<?> list && list.isEmpty();
  }
}
