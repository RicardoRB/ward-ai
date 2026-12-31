class Passing {
  @Parameters(method = "present")
  void run() {
  }

  Object present() {
    return null;
  }
}

class Sourced {
  @Parameters(source = Cases.class, method = "other")
  public void takes(int a) {}
}
