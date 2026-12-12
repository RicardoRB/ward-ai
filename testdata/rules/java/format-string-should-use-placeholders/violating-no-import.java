class T {
    void f(int x) {
        checkArgument(x > 0, "x must be positive: " + x);
    }
}
