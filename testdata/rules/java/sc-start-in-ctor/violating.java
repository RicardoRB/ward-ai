class Sample {
  Sample(Thread t) {
    t.start();
  }
}

final class Holder {
  static class Open {
    Open(Thread t) {
      t.start();
    }
  }
}

enum Bodied {
  ONE {};

  Bodied() {
    new Thread().start();
  }
}

class Wrapped {
  Wrapped(Thread t) {
    new Object() {
      {
        t.start();
      }
    };
  }
}
