class Registry implements Cloneable {
  private static Registry instance = new Registry();

  public Registry() {
  }
}

final class QuotedJavaSingSingletonImplementsCloneable {
  // class Registry implements Cloneable {
  private String quoted = "class Registry implements Cloneable {";
}
