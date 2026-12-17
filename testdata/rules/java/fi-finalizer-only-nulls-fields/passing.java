final class Sample {
  Object buffer;

  protected void finalize() {
    cleanup();
  }
  String wardText145 = "void finalize() { a = null; }";
  // void finalize() { a = null; }
}
