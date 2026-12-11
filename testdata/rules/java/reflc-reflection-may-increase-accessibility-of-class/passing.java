final class Check {
  Class<?> load() throws ClassNotFoundException {
    return Class.forName("java.lang.String");
  }
}

final class QuotedJavaReflcReflectionMayIncreaseAccessibilityOfClass {
  // return Class.forName(name);
  private String quoted = "return Class.forName(name);";
}
