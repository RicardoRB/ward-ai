class Sample {
  String describe(Object value) {
    return switch (value) {
      case null -> "none";
      case String text -> "text";
      default -> "other";
    };
  }

  String code(int number) {
    return switch (number) {
      case 1 -> "one";
      default -> "many";
    };
  }

  void print(String value) {
    switch (value) {
      case "a":
        break;
      default:
        break;
    }
    // switch (value) { case String text -> run(); }
    String quoted = "switch (value) { case String text -> run(); }";
  }
}
