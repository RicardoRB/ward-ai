class Sample {
  private static final ThreadLocal<String> SHARED = new ThreadLocal<>();
  static final java.lang.ThreadLocal<Integer> OTHER = new java.lang.ThreadLocal<>();

  void run() {
    String value = SHARED.get();
    // ThreadLocal<String> hidden = null;
    String text = "ThreadLocal<String> hidden = null;";
  }
}
