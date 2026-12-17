class Messages {
    private static final String FAILED = "Cannot read %s at %d";
    private static final String GREETING = "Hello %s";

    String failure(String name, int line) {
        return String.format(FAILED, name, line);
    }

    String greet(String name) {
        return GREETING.formatted(name);
    }
}
