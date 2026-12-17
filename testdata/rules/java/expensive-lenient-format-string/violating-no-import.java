class T {
    void run(int n) {
        checkArgument(n > 0, String.format("bad %d", n));
    }
}
