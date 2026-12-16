class Violating {
  boolean run(Object value) {
    if (value instanceof String text) {
      return text.isEmpty();
    }
    return value instanceof java.util.List<?> list && list.isEmpty();
  }
}
