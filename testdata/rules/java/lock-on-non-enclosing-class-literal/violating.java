class Example {
    void method() {
        synchronized (Other.class) {
        }
    }

    static class Nested {
        void run() {
            synchronized (java.util.List.class) {
            }
        }
    }
}
