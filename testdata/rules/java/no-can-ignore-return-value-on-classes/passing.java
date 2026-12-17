final class T {
  @CanIgnoreReturnValue
  T run() { return this; }
}

final class QuotedJavaNoCanIgnoreReturnValueOnClasses {
  // @CanIgnoreReturnValue
  private String quoted = "@CanIgnoreReturnValue";
}
