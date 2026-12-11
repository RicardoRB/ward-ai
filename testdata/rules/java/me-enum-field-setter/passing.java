enum Mode {
  FAST;

  private int count;

  public int count() {
    return count;
  }
}

final class QuotedJavaMeEnumFieldSetter {
  // public void setCount(int count) {
  private String quoted = "public void setCount(int count) {";
}
