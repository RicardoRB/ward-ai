class Violating {
  @Parameters(method = "present,missing")
  void run() {
  }

  Object present() {
    return null;
  }
}

class Unsourced {
  @Parameters(method = "other")
  public void takes(int a) {}
}
