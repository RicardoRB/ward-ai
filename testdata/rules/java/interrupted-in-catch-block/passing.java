class Waiter {
    void await(Object lock) {
        try {
            lock.wait();
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new IllegalStateException(e);
        }
    }

    boolean other(Object lock) {
        try {
            lock.wait();
        } catch (IllegalStateException e) {
            return Thread.interrupted();
        } catch (InterruptedException e) {
            boolean flag = Thread.interrupted();
            return flag;
        }
        return false;
    }

    void text() {
        // catch (InterruptedException e) { Thread.interrupted(); }
        String line = "catch (InterruptedException e) { Thread.interrupted(); }";
    }
}
