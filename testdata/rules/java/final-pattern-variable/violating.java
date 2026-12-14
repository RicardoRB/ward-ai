class Violating {
  boolean run(Object value) {
    if (value instanceof String text) {
      return text.isEmpty();
    }
    return value instanceof java.util.List<?> list && list.isEmpty();
  }

  String describe(Object value) {
    return switch (value) {
      case Integer number -> "number " + number;
      default -> "other";
    };
  }
}
