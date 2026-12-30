class Registry {
  private static Registry instance = new Registry();

  private Registry() {
  }
}

final class QuotedJavaSingSingletonImplementsCloneMethod {
  // class Registry {
  private String quoted = "class Registry {";
}

final class Single {
  private static final Single INSTANCE = new Single();

  private Single() {
  }

  public static Single getInstance() {
    return INSTANCE;
  }

  @Override
  protected Object clone() throws CloneNotSupportedException {
    // one instance only
    throw new CloneNotSupportedException();
  }
}
