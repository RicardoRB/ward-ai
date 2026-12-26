import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutorService;

final class Futures {
  void run(ExecutorService executor, Runnable task) {
    executor.submit(task);
    CompletableFuture.runAsync(task);
  }
}

final class Dropped {
  java.util.concurrent.CompletableFuture<String> save(String s) {
    return java.util.concurrent.CompletableFuture.completedFuture(s);
  }

  void trulyIgnored(String s) {
    save(s);
  }

  void chained(String s) {
    save(s).thenApply(r -> r);
  }
}

final class Unrecorded {
  void run(ExecutorService service, Runnable job, Mocks mocks) {
    service.submit(job);
    mocks.expectLastCall();
    service.submit(job);
    check(service).submit(job);
  }
}
