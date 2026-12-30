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
