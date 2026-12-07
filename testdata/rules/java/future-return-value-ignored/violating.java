import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutorService;

final class Futures {
  void run(ExecutorService executor, Runnable task) {
    executor.submit(task);
    CompletableFuture.runAsync(task);
  }
}
