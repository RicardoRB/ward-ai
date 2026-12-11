package demo;

final class Shutdown {
  void finish() {
    System.out.close();
    System.err.close();
  }
}
