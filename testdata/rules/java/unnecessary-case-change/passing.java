class Roles {
  void check(String name) {
    if (name.equalsIgnoreCase("admin")) {
      grant();
    }
  }

  void grant() {}
}

final class QuotedJavaUnnecessaryCaseChange {
  // if (name.toLowerCase().equals("admin")) {
  private String quoted = "if (name.toLowerCase().equals(\"admin\")) {";
}
