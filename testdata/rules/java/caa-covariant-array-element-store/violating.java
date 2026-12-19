class Violating {
  void m() {
    Object[] names = new String[2];
    names[0] = "ok";
    names[1] = 5;
    names[2] = new StringBuilder();
  }
}
