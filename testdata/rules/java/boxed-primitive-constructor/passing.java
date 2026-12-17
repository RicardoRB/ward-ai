package demo;

final class Boxes {
  // new Integer(5) always allocates
  static final String TEXT = "new Integer(5)";

  Integer count() {
    return Integer.valueOf(5);
  }

  Object plain() {
    return new Object();
  }

  Thread worker(Runnable task) {
    return new Thread(task);
  }
}
