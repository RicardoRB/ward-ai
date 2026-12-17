class Pool {
  void finalize() throws Throwable {
    cleanup();
    super.finalize();
  }

  void cleanup() {}
  String wardText152 = "void finalize() { run(); }";
  // void finalize() { run(); }
}
