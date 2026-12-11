class Sample {
  private Object readResolve() {
    return this;
  }
}

final class QuotedJavaSeReadResolveMustReturnObject {
  // private Sample readResolve() {
  private String quoted = "private Sample readResolve() {";
}
