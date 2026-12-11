class Sample {
  String run(Object value, Object other) {
    if (value instanceof String text) {
      return text.trim();
    }
    if (value instanceof Integer) {
      return "int";
    }
    if (value instanceof Long) {
      Long cast = (Long) other;
      return cast.toString();
    }
    if (value instanceof Short) {
      Object same = (Number) value;
      return same.toString();
    }
    // if (value instanceof String) { String s = (String) value; }
    String quoted = "if (value instanceof String) { String s = (String) value; }";
    return "";
  }
}
