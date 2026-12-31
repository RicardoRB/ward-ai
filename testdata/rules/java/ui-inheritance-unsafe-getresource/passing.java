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

final class Sealed {
  Object load() {
    return getClass().getResource("a.txt");
  }
}

enum Single {
  ONE;

  Object load() {
    return getClass().getResourceAsStream("a.txt");
  }
}

record Named(String name) {
  Object load() {
    return getClass().getResource(name);
  }
}
