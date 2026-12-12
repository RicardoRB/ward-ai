class Violating {
  boolean interactive() {
    return System.console() != null;
  }

  boolean batch() {
    return null == System.console();
  }
}
