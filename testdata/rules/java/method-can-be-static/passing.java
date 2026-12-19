class Format {
  private int width;

  private static String pad(String text) {
    return text;
  }

  private String padded(String text) {
    return text + width;
  }

  private String again(String text) {
    return this.pad(text);
  }

  private String twice(String text) {
    return padded(text);
  }

  @Deprecated
  private String old(String text) {
    return text;
  }

  private void readObject(java.io.ObjectInputStream in) {}
}

class Child extends Format {
  private String inherited() {
    return extra();
  }
}
