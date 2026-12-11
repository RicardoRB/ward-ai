class Sample {
  void run(Object value) {
    switch (value) {
      case String text -> {
        if (text.isEmpty()) {
          System.out.println("empty");
        }
      }
      case Integer number -> { if (number > 3) System.out.println(number); }
      default -> { }
    }
  }
}
