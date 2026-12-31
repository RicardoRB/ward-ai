class Sample {
  void run(Thread t) {
    t.start();
  }
}

final class Sealed {
  private final Thread worker = new Thread(() -> {});

  Sealed() {
    worker.start();
  }
}

record Started(Thread worker) {
  Started {
    worker.start();
  }
}

enum Single {
  ONE;

  Single() {
    new Thread(() -> {}).start();
  }
}

class Outer {
  private static final class Inner {
    Inner(Thread t) {
      t.start();
    }
  }
}
