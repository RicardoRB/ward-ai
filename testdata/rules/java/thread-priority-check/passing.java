package demo;

final class Workers {
  // thread.setPriority(5) does not port
  static final String TEXT = "thread.setPriority(5)";

  void name(Thread thread) {
    thread.setName("worker");
  }
}
