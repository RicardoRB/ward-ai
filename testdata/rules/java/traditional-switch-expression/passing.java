class Sample {
  int size(String name) {
    int result = switch (name) {
      case "a" -> 1;
      default -> 2;
    };
    switch (name) {
      case "b":
        result++;
        break;
      default:
        break;
    }
    // return switch (name) { case "a": yield 1; default: yield 2; };
    String quoted = "switch (name) { case a: yield 1; }";
    return result;
  }
}
