import java.util.concurrent.Future;
import java.util.TimerTask;

class Cancels {
    void stop(Future<?> future, boolean mayInterrupt, TimerTask task) {
        future.cancel(false);
        future.cancel(mayInterrupt);
        task.cancel();
    }

    String text() {
        // future.cancel(true)
        return "future.cancel(true)";
    }
}
