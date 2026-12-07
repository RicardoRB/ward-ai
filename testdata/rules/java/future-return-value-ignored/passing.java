import java.util.concurrent.ExecutorService;
import java.util.concurrent.Future;

final class Futures {
  void run(ExecutorService executor, Runnable task) {
    Future<?> unusedFuture = executor.submit(task);
    executor.execute(task);
  }
}
