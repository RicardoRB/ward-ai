class Passing {
  void run(boolean bad, Exception cause) throws Exception {
    if (bad) {
      throw new IllegalStateException("the state is bad");
    }
    if (cause != null) {
      throw new IllegalArgumentException(cause);
    }
    throw cause;
  }

  RuntimeException failure() {
    return new RuntimeException();
  }

  void other() {
    throw failure();
  }
}
