class Registry implements java.io.Serializable {
  private static Registry instance = new Registry();

  private Registry() {
  }

  private Object readResolve() {
    return instance;
  }
}

final class QuotedJavaSingSingletonImplementsSerializable {
  // class Registry implements java.io.Serializable {
  private String quoted = "class Registry implements java.io.Serializable {";
}
