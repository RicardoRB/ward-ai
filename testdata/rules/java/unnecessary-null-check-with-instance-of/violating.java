class Violating {
  boolean run(Object value) {
    if (value != null && value instanceof String) {
      return true;
    }
    return value != null && value instanceof Integer && value.hashCode() > 1;
  }
}
