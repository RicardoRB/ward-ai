final class Names {
  boolean same(String name) {
    return name.equals("x");
  }
}

final class QuotedJavaSelfEquals {
  // return name.equals(name);
  private String quoted = "return name.equals(name);";
}
