class Violating {
  void run(int input) {
    int first = input;
    int a = 1;
    int b = 2;
    int c = 3;
    int d = 4;
    System.out.println(first + a + b + c + d);
  }
}

class NotAClock {
  long read(long input) {
    long first = Math.abs(input);
    int a = 1;
    int b = 2;
    int c = 3;
    int d = 4;
    return first + a + b + c + d;
  }
}

class OwnClock {
  static class Stopwatch {
    static Stopwatch createStarted() {
      return new Stopwatch();
    }
  }

  void run() {
    Stopwatch watch = Stopwatch.createStarted(); // BAD
    one();
    two();
    three();
    four();
    watch.stop();
  }
}
