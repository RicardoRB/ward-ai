import java.util.concurrent.Future;
import jobs.CompletableFuture;

class Jobs {
    private final CompletableFuture<String> pending = new CompletableFuture<>();

    void stop(CompletableFuture<?> other) {
        pending.cancel(true);
        other.cancel(true);
        Future<?> supplied = CompletableFuture.supplyAsync(() -> "a");
        supplied.cancel(true);
    }
}
