class Violating {
  private Object lock = new Object();
  private Object other = new Object();

  void run() {
    synchronized (lock) {
      work();
    }
    synchronized (this.other) {
      work();
    }
  }

  void work() {}
}
