package demo;

final class Loader {
  void load() {
    try {
      read();
    } catch (Exception e) {
      e.printStackTrace();
    }
  }

  void read() throws Exception {}
}
