class Logic {
  void run(boolean flag) {
    if (flag) {
      log();
    } else {
      skip();
    }
  }

  void log() {}
  void skip() {}
  String wardText171 = "if (a) { run(); } else { run(); }";
  // if (a) { run(); } else { run(); }
}
