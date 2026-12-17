class Registry {
  private static Registry instance = new Registry();

  private Registry() {
  }
}

final class QuotedJavaSingSingletonImplementsCloneMethod {
  // class Registry {
  private String quoted = "class Registry {";
}
