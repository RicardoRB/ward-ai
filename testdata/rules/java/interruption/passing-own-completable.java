class CompletableFuture<T> {
    void cancel(boolean now) { }
}

class Jobs {
    private final CompletableFuture<String> pending = new CompletableFuture<>();

    void stop(CompletableFuture<?> other) {
        pending.cancel(true);
        other.cancel(true);
        var created = new CompletableFuture<>();
        created.cancel(true);
    }
}
