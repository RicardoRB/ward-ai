import com.google.common.base.Throwables;

class Rethrow {
    void run(Runnable task) {
        try {
            task.run();
        } catch (Exception e) {
            Throwables.throwIfUnchecked(e);
            throw new IllegalStateException(e);
        }
    }

    void other(Runnable task, Exception cause) {
        try {
            task.run();
        } catch (RuntimeException e) {
            Throwables.throwIfUnchecked(cause);
        }
    }

    void text() {
        // catch (RuntimeException e) { Throwables.throwIfUnchecked(e); }
        String line = "catch (RuntimeException e) { Throwables.throwIfUnchecked(e); }";
    }
}
