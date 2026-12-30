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

class Unchanged {
  private int total;

  void run(Object value, int limit) {
    switch (value) {
      case Integer number -> {
        if (number > total + limit) {
          total = limit;
        }
      }
      default -> { }
    }
  }
}
