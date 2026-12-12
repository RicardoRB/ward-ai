final class Boxing {
  Integer boxed() {
    return Integer.valueOf(42);
  }
}

final class QuotedJavaPrimitiveWrapperInstantiation {
  // return new Integer(42);
  private String quoted = "return new Integer(42);";
}
