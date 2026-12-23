package demo;

final class Workers {
  void tune(Thread thread) {
    thread.setPriority(5);
    int current = thread.getPriority();
    Thread.yield();
  }

  void copy(Thread from, Thread to) {
    to.setPriority(from.getPriority());
  }
}
