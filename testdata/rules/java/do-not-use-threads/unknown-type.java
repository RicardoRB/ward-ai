import java.util.concurrent.ExecutorService;

class Sample {
  private ExecutorService pool;

  void run(Runnable task) {
    Thread worker = new Thread(task);
    worker.start();
  }
}
