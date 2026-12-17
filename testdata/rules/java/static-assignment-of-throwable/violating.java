class Failures {
    static final IllegalStateException CLOSED = new IllegalStateException("closed");
    private static Error broken = new AssertionError("broken");
    public static final Exception FAILED;

    static {
        FAILED = new Exception("failed");
    }
}
