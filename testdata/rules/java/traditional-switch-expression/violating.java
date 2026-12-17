class Sample {
  int size(String name) {
    return switch (name) {
      case "a":
        yield 1;
      default:
        yield 2;
    };
  }
}
