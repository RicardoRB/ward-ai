class Waiter {
    void await(Object lock) {
        try {
            lock.wait();
        } catch (InterruptedException e) {
            Thread.interrupted();
            throw new IllegalStateException(e);
        }
    }

    void multi(Object lock) {
        try {
            lock.wait();
        } catch (InterruptedException | RuntimeException e) {
            if (lock != null) {
                Thread.interrupted();
            }
        }
    }
}
