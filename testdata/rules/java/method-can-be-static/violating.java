class Format {
  private int width;

  private String pad(String text, int size) {
    return text + size;
  }

  int width() {
    return width;
  }
}
