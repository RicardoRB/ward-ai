class Failures {
    final IllegalStateException closed = new IllegalStateException("closed");
    static final String MESSAGE = "closed";
    static final Object LOCK = new Object();
    static Failures instance = new Failures();

    static IllegalStateException closed() {
        return new IllegalStateException(MESSAGE);
    }

    // static final Exception COMMENT = new Exception("x");
    String text = "static final Exception TEXT = new Exception(\"x\");";
}
