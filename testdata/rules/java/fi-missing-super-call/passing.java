final class Sample {
  protected void finalize() throws Throwable {
    cleanup();
    super.finalize();
  }
  String wardText146 = "void finalize() { run(); }";
  // void finalize() { run(); }
}
