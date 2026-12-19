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

  int records(Object value) {
    return switch (value) {
      case Point(int x, int y) -> x + y;
      case Box(Point(final int x, var y)) -> x + y;
      case Pair<String>(String first, final String second) -> first.length();
      default -> 0;
    };
  }

  boolean inRecord(Object value) {
    return value instanceof Point(int x, final int y) && y > 0;
  }
}
