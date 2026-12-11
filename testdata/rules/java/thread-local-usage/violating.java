class Sample {
  private final ThreadLocal<String> perInstance = new ThreadLocal<>();

  void run() {
    ThreadLocal<Integer> local = new ThreadLocal<>();
    local.set(1);
  }
}
