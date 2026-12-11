class Pool {
  void finalize() {
    cleanup();
    super.finalize();
  }

  void cleanup() {}
  String wardText153 = "void finalize() { super.finalize(); }";
  // void finalize() { super.finalize(); }
}
