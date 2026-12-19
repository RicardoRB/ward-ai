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

  String reassigned(Object value) {
    if (value instanceof String text) {
      text = text.trim();
      return text;
    }
    if (value instanceof Integer count) {
      count++;
      return "" + count;
    }
    return switch (value) {
      case final Long number -> "number " + number;
      default -> "other";
    };
  }

  String cases(Object value) {
    return switch (value) {
      case final Integer n when n > 0 -> "positive";
      case final java.util.List<String> list -> "list " + list.size();
      case Character c -> {
        c = 'x';
        yield "char " + c;
      }
      default -> "other";
    };
  }

  int colon(Object value) {
    switch (value) {
      case final String text:
        return text.length();
      default:
        return 0;
    }
  }
}
