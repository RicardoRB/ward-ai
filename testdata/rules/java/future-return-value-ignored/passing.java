import java.util.concurrent.ExecutorService;
import java.util.concurrent.Future;
import org.easymock.EasyMock;
import static org.mockito.Mockito.doReturn;
import static org.mockito.Mockito.verify;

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

final class Recorded {
  void record(ExecutorService service, Runnable job, Future<?> result) {
    service.submit(job);
    EasyMock.expectLastCall().andReturn(result);
    verify(service).submit(job);
    doReturn(result).when(service).submit(job);
  }
}
