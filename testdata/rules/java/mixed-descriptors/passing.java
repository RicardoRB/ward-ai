final class Passing {
  Object run() {
    return Foo.getDescriptor().findFieldByNumber(Foo.ID_FIELD_NUMBER);
  }
}

final class QuotedJavaMixedDescriptors {
  // return Foo.getDescriptor().findFieldByNumber(Bar.ID_FIELD_NUMBER);
  private String quoted = "return Foo.getDescriptor().findFieldByNumber(Bar.ID_FIELD_NUMBER);";
}
