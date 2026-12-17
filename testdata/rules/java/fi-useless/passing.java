final class Sample {
  protected void finalize() throws Throwable {
    cleanup();
    super.finalize();
  }
  String wardText149 = "void finalize() { super.finalize(); }";
  // void finalize() { super.finalize(); }
}
