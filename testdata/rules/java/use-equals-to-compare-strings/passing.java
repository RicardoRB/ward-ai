class Login {
  boolean admin(String name) {
    return name.equals("admin");
  }
}

final class QuotedJavaUseEqualsToCompareStrings {
  // return name == "admin";
  private String quoted = "return name == \"admin\";";
}
