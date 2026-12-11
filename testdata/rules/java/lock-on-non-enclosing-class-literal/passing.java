class Example {
    void method() {
        synchronized (Example.class) {
        }
        synchronized (this) {
        }
        synchronized (getClass()) {
        }
    }

    static class Nested {
        void run() {
            synchronized (Nested.class) {
            }
            synchronized (Example.class) {
            }
        }
    }

    String text() {
        // synchronized (Other.class) {}
        return "synchronized (Other.class) {}";
    }
}
