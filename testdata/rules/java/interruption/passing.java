import java.util.ArrayList;
import java.util.List;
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

interface Job<T> {
    void cancel(boolean now);

    default void abort() {
        cancel(true);
    }
}

class Upload implements Job<String>, Runnable, java.io.Serializable {
    public void cancel(boolean now) { }

    public void run() {
        cancel(true);
        this.cancel(true);
        Runnable later = () -> cancel(true);
    }

    class Part {
        void drop() {
            cancel(true);
        }
    }
}

class Retry extends Upload {
    void again() {
        cancel(true);
        this.cancel(true);
    }
}

class Worker extends Thread implements Comparable<Worker> {
    void cancel(boolean now) {
        interrupt();
    }

    public int compareTo(Worker other) {
        other.cancel(true);
        return 0;
    }
}

enum Stage {
    ONE;

    void cancel(boolean now) { }

    void stop() {
        cancel(true);
    }
}

record Lease(String owner) {
    void cancel(boolean now) { }
}

class Ring extends Ring.Link {
    static class Link extends Ring {
        void cancel(boolean now) { }
    }
}

class Holder {
    static class Task {
        void cancel(boolean now) { }
    }
}

class Owns {
    private final Job<String> pending = new Upload();
    private final Upload upload = new Upload();
    private final Object plain = new Object();

    Owns(Job<?> first) {
        first.cancel(true);
    }

    <T> void parameters(Job<T> job, Upload typed, Holder.Task nested, Lease lease, Stage stage, Worker worker, Ring ring) {
        job.cancel(true);
        typed.cancel(true);
        nested.cancel(true);
        lease.cancel(true);
        stage.cancel(true);
        worker.cancel(true);
    }

    void fields() {
        pending.cancel(true);
        this.pending.cancel(true);
        upload.cancel(true);
    }

    void locals(List<Upload> uploads, Object raw) {
        Job<String> declared = load();
        declared.cancel(true);
        var created = new Upload();
        created.cancel(true);
        var loaded = this.load();
        loaded.cancel(true);
        var nested = new Holder.Task();
        nested.cancel(true);
        Runnable held = new Upload();
        for (Upload each : uploads) {
            each.cancel(true);
        }
        Job<String> lambda = now -> { };
        lambda.cancel(true);
        uploads.forEach((Upload one) -> one.cancel(true));
        ((Upload) raw).cancel(true);
        new Upload().cancel(true);
        new Job<String>() {
            public void cancel(boolean now) { }
        }.cancel(true);
        load().cancel(true);
    }

    private Job<String> load() {
        return upload;
    }

    void local() {
        class Step {
            void cancel(boolean now) { }

            void stop() {
                cancel(true);
            }
        }
        new Step().cancel(true);
        Step step = new Step();
        step.cancel(true);
    }

    Object anonymous() {
        return new Job<String>() {
            public void cancel(boolean now) { }

            void stop() {
                cancel(true);
            }
        };
    }
}

class Factories {
    void constant(String value) {
        Future<String> ready = Futures.constantFuture(value);
        ready.cancel(true);
        com.acme.Futures.failed().cancel(true);
    }
}
