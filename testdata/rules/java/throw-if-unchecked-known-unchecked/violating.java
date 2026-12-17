import com.google.common.base.Throwables;

class Rethrow {
    void run(Runnable task) {
        try {
            task.run();
        } catch (RuntimeException e) {
            Throwables.throwIfUnchecked(e);
            throw new IllegalStateException(e);
        }
    }
}
