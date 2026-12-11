class Sample {
  Object clone() throws CloneNotSupportedException {
    throw new CloneNotSupportedException();
  }
}

final class QuotedJavaNpCloneCouldReturnNull {
  // Object clone() {
  private String quoted = "Object clone() {";
}
