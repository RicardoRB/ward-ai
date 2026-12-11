class SwitchesOk {
  String good(int a) {
    switch (a) {
      case 1:
        return "x";
      case 2:
        return "z";
      default:
        return "y";
    }
  }
  String wardText66 = "switch (x) { case 1: run(); break; case 2: run(); break; }";
  // switch (x) { case 1: run(); case 2: run(); }
}
