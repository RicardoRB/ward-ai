class Joins {
    void await(Thread worker) {
        boolean interrupted = false;
        while (true) {
            try {
                worker.join();
                break;
            } catch (InterruptedException e) {
                interrupted = true;
            }
        }
        if (interrupted) {
            Thread.currentThread().interrupt();
        }
    }

    void timed(Thread worker) throws InterruptedException {
        worker.join();
        String joined = String.join(",", "a", "b");
    }

    void bounded(Thread worker) {
        try {
            worker.join(100);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }

    String text() {
        // try { worker.join(); } catch (InterruptedException e) {}
        return "try { worker.join(); } catch (InterruptedException e) {}";
    }
}
