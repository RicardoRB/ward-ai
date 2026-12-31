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

class OuterStillFixed {
  String f(Object o, boolean flag) {
    Runnable r =
        new Runnable() {
          boolean flag;

          public void run() {
            flag = false;
          }
        };
    switch (o) {
      case String s -> { // BAD
        if (flag) {
          use(s);
        }
      }
      default -> { }
    }
  }
}

class AssignedOnce {
  void run(Object value) {
    int limit;
    limit = 3;
    switch (value) {
      case Integer number -> {
        if (number > limit) {
          System.out.println(number);
        }
      }
      default -> { }
    }
  }
}
