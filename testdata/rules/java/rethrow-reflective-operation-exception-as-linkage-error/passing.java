final class Loader {
  Class<?> load(String name) {
    try {
      return Class.forName(name);
    } catch (ClassNotFoundException e) {
      throw new LinkageError(name, e);
    }
  }

  void read() {
    try {
      source();
    } catch (IOException e) {
      throw new AssertionError(e);
    }
    try {
      source();
    } catch (IllegalAccessException e) {
      throw new IllegalStateException(e);
    }
    // catch (ClassNotFoundException e) { throw new AssertionError(e); }
    String text = "catch (ClassNotFoundException e) { throw new AssertionError(e); }";
  }
}
