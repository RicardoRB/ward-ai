final class Check {
  Object field(Class<?> type) throws NoSuchFieldException {
    return type.getDeclaredField("value");
  }
}

final class QuotedJavaReflfReflectionMayIncreaseAccessibilityOfField {
  // return type.getDeclaredField(name);
  private String quoted = "return type.getDeclaredField(name);";
}
