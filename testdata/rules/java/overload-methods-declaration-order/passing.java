class Passing {
  void run(int a) {}
  void run(String a) {}
  void stop() {}
}

class NestedEnumMethods {
  enum State {
    ON {
      boolean active() {
        return true;
      }
    };

    abstract boolean active();
  }

  void other() {}

  boolean active() {
    return State.ON.active();
  }
}
