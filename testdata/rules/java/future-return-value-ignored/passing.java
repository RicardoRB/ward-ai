import java.util.concurrent.ExecutorService;
import java.util.concurrent.Future;

final class Futures {
  void run(ExecutorService executor, Runnable task) {
    Future<?> unusedFuture = executor.submit(task);
    executor.execute(task);
  }
}

final class Handled {
  java.util.concurrent.CompletableFuture<String> save(String s) {
    return java.util.concurrent.CompletableFuture.completedFuture(s);
  }

  void handled(String s) {
    save(s).whenComplete((r, t) -> {
      if (t != null) {
        System.err.println(t);
      }
    });
  }

  void handledExceptionally(String s) {
    save(s).exceptionally(t -> null);
  }
}
