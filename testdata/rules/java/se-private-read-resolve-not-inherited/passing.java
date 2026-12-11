final class Single implements java.io.Serializable {
  private Object readResolve() {
    return this;
  }
}

final class QuotedJavaSePrivateReadResolveNotInherited {
  // class Single implements java.io.Serializable {
  private String quoted = "class Single implements java.io.Serializable {";
}
