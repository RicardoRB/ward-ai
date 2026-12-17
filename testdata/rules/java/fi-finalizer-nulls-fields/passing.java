final class Sample {
  Object buffer;

  protected void finalize() {
    cleanup();
  }
  String wardText144 = "void finalize() { a = null; run(); }";
  // void finalize() { a = null; run(); }
}
