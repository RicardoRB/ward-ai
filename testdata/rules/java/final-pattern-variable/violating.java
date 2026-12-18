class Violating {
  boolean run(Object value) {
    if (value instanceof String text) {
      return text.isEmpty();
    }
    return value instanceof java.util.List<?> list && list.isEmpty();
  }

  String cases(Object value) {
    return switch (value) {
      case Integer n when n > 0 -> "positive";
      case java.util.List<String> list -> "list " + list.size();
      default -> "other";
    };
  }

  int colon(Object value) {
    switch (value) {
      case String text:
        return text.length();
      default:
        return 0;
    }
  }
}
