class T {
    void f(int x) {
        if (x < 0) {
            throw new IllegalArgumentException("x must not be negative");
        }
    }
}
