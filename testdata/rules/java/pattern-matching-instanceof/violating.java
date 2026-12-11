class Sample {
  String run(Object value, boolean flag) {
    if (value instanceof String) {
      String text = (String) value;
      return text.trim();
    }
    if (value instanceof Number && flag) {
      Number n = (Number) value;
      return n.toString();
    }
    return "";
  }
}
