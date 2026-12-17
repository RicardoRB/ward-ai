final class Sample {
  Object load() {
    Object resource = Sample.class.getResource("a.txt");
    return resource;
  }
}

final class QuotedJavaUiInheritanceUnsafeGetresource {
  // Object resource = getClass().getResource("a.txt");
  private String quoted = "Object resource = getClass().getResource(\"a.txt\");";
}
