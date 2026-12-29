import java.util.TimerTask;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Future;

class Cancels {
    private final CompletableFuture<String> pending = new CompletableFuture<>();
    private final Future<String> ready = CompletableFuture.completedFuture("ready");

    void stop(Future<?> future, boolean mayInterrupt, TimerTask task) {
        future.cancel(false);
        future.cancel(mayInterrupt);
        task.cancel();
    }

    void declared(CompletableFuture<?> parameter, java.util.concurrent.CompletableFuture<Void> qualified) {
        parameter.cancel(true);
        qualified.cancel(true);
        pending.cancel(true);
        this.pending.cancel(true);
        ready.cancel(true);
        CompletableFuture<String> local = load();
        local.cancel(true);
    }

    void created() {
        Future<String> empty = new CompletableFuture<>();
        empty.cancel(true);
        var supplied = CompletableFuture.supplyAsync(() -> "a");
        supplied.cancel(true);
        Future<Void> run = java.util.concurrent.CompletableFuture.runAsync(() -> { });
        run.cancel(true);
        var chained = CompletableFuture.completedFuture(1).thenApply(n -> n + 1).orTimeout(1, java.util.concurrent.TimeUnit.SECONDS);
        chained.cancel(true);
        CompletableFuture.failedFuture(new IllegalStateException()).cancel(true);
        CompletableFuture.allOf(supplied).cancel(true);
        CompletableFuture.anyOf(supplied).cancel(true);
        new CompletableFuture<>().cancel(true);
    }

    void helpers() {
        load().cancel(true);
        Future<String> done = done("a");
        done.cancel(true);
    }

    private CompletableFuture<String> load() {
        return new CompletableFuture<>();
    }

    private static Future<String> done(String value) {
        Future<String> result = CompletableFuture.completedFuture(value);
        return result;
    }

    String text() {
        // future.cancel(true)
        return "future.cancel(true)";
    }
}
