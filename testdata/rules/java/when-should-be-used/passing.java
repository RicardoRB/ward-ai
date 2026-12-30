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

class Reassigned {
  void run(Object value, int limit) {
    limit = limit + 1;
    int seen = 0;
    seen++;
    switch (value) {
      case Integer number -> {
        if (number > limit) {
          System.out.println(number);
        }
      }
      case String text -> {
        if (text.length() > seen) {
          System.out.println(text);
        }
      }
      default -> { }
    }
  }
}

class AssignedTwice {
  void run(Object value) {
    int limit;
    limit = 3;
    limit = 4;
    int seen;
    for (int i = 0; i < 2; i++) {
      seen = i;
      switch (value) {
        case Integer number -> {
          if (number > limit + seen) {
            System.out.println(number);
          }
        }
        default -> { }
      }
    }
  }
}
