class Passing {
  void run(boolean a) {
    if (a) {
      return;
    }
    go();
  }
  int get() {
    return 1;
  }
  void go() {
  }
}

final class QuotedJavaUnnecessaryReturn {
  // void run() {
  private String quoted = "void run() {";
}
