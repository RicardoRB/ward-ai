class Sample {
  void run(Object value) {
    switch (value) {
      case String text when text.isEmpty() -> System.out.println("empty");
      case Integer number -> {
        if (number > 3) {
          System.out.println(number);
        } else {
          System.out.println("small");
        }
      }
      case Long big -> {
        if (big > 3) {
          System.out.println(big);
        }
        System.out.println("long");
      }
      default -> {
        if (value == null) {
          System.out.println("none");
        }
      }
    }
    // case String text -> { if (text.isEmpty()) { run(text); } }
    String quoted = "case String text -> { if (text.isEmpty()) { run(text); } }";
  }
}
