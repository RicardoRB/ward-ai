class Sample {
    /**
     * Fails.
     *
     * @throws AssertionError always
     * @throws IllegalStateException when broken
     */
    void fail() {
        throw new AssertionError("always");
    }

    /**
     * Runs.
     *
     * @throws IllegalArgumentException when wrong
     */
    void run() {}
}
