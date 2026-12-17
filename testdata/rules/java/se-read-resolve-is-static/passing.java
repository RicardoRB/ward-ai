final class Data implements java.io.Serializable {
  public Object readResolve() {
    return null;
  }
}

final class QuotedJavaSeReadResolveIsStatic {
  // public static Object readResolve() {
  private String quoted = "public static Object readResolve() {";
}
