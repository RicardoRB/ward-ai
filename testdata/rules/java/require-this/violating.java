class Violating {
  private int count;
  private String name;

  Violating(int count, String name) {
    this.name = name;
    count = count;
  }

  void rename(String name) {
    name = name.trim();
  }
}
