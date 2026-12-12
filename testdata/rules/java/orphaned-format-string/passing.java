final class Checks {
  void run(Object arg) {
    throw new IllegalArgumentException(String.format("invalid arg: %s", arg));
  }

  void done() {
    throw new IllegalStateException("100% done");
  }

  void percent() {
    throw new IllegalStateException("half is 50%% of it");
  }

  void cause(Throwable cause) {
    throw new IllegalStateException("bad %s", cause);
  }

  void plain() {
    // throw new IllegalStateException("count %d");
    String text = "throw new IllegalStateException(\"count %d\")";
    throw new IllegalStateException("plain message");
  }
}
