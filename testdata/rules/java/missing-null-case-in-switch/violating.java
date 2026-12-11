class Sample {
  String describe(Object value) {
    return switch (value) {
      case String text -> "text";
      case Integer number -> "number";
      default -> "other";
    };
  }

  void print(Object value) {
    switch (value) {
      case String text -> System.out.println(text);
      default -> System.out.println("other");
    }
  }
}
