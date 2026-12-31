import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Future;

class Cancels {
    void stop(Future<?> future) {
        future.cancel(true);
    }

    boolean stopAll(Future<?> first, Future<?> second) {
        return first.cancel(true) && second.cancel(true);
    }

    void submitted(ExecutorService executor, Runnable work) {
        Future<?> running = executor.submit(work);
        running.cancel(true);
        var again = executor.submit(work);
        again.cancel(true);
    }

    void reassigned(ExecutorService executor, Runnable work) {
        Future<?> task = new CompletableFuture<>();
        task = executor.submit(work);
        task.cancel(true);
    }

    void shadowed(CompletableFuture<?> pending, ExecutorService executor, Runnable work) {
        Runnable stop = () -> {
            Future<?> inner = executor.submit(work);
            inner.cancel(true);
        };
    }

    void unknown() {
        start().cancel(true);
    }

    Future<?> start() {
        return CompletableFuture.completedFuture("may be replaced by a subclass");
    }
}

class Starters {
    void invoke(Runnable work) {
        Future<?> running = Pools.submit(work);
        running.cancel(true);
    }
}

class Bg {
    static Future<?> start(ExecutorService pool, Runnable work) {
        return pool.submit(work);
    }

    void stop(ExecutorService pool, Runnable work) {
        Future<?> started = Bg.start(pool, work);
        started.cancel(true);
    }
}
