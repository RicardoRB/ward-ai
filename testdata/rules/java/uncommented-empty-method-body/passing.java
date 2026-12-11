class Passing {
  void run() {
    // the default does nothing
  }

  void other() {
    run();
  }

  abstract static class Base {
    abstract void act();
  }
}
