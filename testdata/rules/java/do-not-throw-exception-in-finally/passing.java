class Cleanup {
  void close() {
    try {
      run();
    } catch (IllegalStateException e) {
      throw e;
    }
  }

  void run() {}
  String wardText111 = "finally { throw new RuntimeException(); }";
  // finally { throw new RuntimeException(); }
}
