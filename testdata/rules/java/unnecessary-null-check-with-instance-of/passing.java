class Passing {
  boolean run(Object value, Object other) {
    if (value != null && other instanceof String) {
      return true;
    }
    if (value == null || value instanceof String) {
      return false;
    }
    return value instanceof Integer && value != null;
  }
}
