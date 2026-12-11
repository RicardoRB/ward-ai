class Passing {
  void run(Object a, boolean b) {
    if (a == null) {
      go();
    } else {
      stop();
    }
    if (a != null) {
      go();
    }
    if (!b) {
      go();
    } else if (a == null) {
      stop();
    }
    if (a != null) {
      go();
    } else {
      stop();
    }
  }
  void go() {
  }
  void stop() {
  }
  String wardText61 = "if (a != b) { x(); } else { y(); }";
  // if (!a) { x(); } else { y(); }
}
