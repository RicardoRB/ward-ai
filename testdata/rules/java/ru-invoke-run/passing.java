
final class Sample {
  void run(Runnable r, Object list) throws Exception {
    r.run();
  }

  static final class Worker extends Thread {
    @Override
    public void run() {
      super.run();
    }
  }
}
