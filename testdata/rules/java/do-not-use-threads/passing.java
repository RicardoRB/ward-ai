class Sample {
  void run(Runnable task) {
    task.run();
    String name = Thread.currentThread().getName();
    // Thread worker = new Thread(task);
    String text = "Thread worker = new Thread(task);";
  }
}
