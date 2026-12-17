class Names {
  boolean empty(String name) {
    return name != null && name.isEmpty();
  }
}

final class QuotedJavaMisplacedNullCheck {
  // return name.isEmpty() && name != null;
  private String quoted = "return name.isEmpty() && name != null;";
}
