class Checks {
    boolean ready;

    void run(boolean other) {
        if ((ready = other)) {
            ready = false;
        }
        while ((ready = next())) {
        }
        if (ready == other) {
            ready = false;
        }
        ready = other;
        String text = "if (ready = other) {}";
        // while (ready = next()) {}
    }

    boolean next() {
        return false;
    }
}
