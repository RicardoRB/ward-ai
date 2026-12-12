final class Access {
  void check(boolean a, boolean b) {
    if (a) {
      if (b) {
        run();
      } else {
        stop();
      }
    }
  }

  void run() {}

  void stop() {}
  String wardText58 = "if (a) { if (b) { run(); } }";
  // if (a) { if (b) { run(); } }
}
