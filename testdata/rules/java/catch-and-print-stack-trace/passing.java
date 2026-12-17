package demo;

final class Loader {
  // e.printStackTrace() writes to the standard error
  static final String TEXT = "e.printStackTrace()";

  void load(Exception e) {
    e.printStackTrace();
  }

  void quiet() {
    try {
      read();
    } catch (Exception e) {
      throw new IllegalStateException(e);
    }
  }

  void read() throws Exception {}
}
