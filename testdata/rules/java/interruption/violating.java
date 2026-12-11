import java.util.concurrent.Future;

class Cancels {
    void stop(Future<?> future) {
        future.cancel(true);
    }

    boolean stopAll(Future<?> first, Future<?> second) {
        return first.cancel(true) && second.cancel(true);
    }
}
