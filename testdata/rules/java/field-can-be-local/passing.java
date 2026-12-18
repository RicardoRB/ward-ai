class Parser {
  private StringBuilder buffer;
  private int count = 0;
  private int total;
  private int shared;

  String parse(String input) {
    buffer = new StringBuilder();
    buffer.append(input);
    return buffer.toString();
  }

  String again(String input) {
    buffer.append(input);
    return buffer.toString();
  }

  void add() {
    count = count + 1;
  }

  void sum() {
    total = 1;
  }

  int read() {
    return total;
  }

  void first() {
    shared = 1;
  }

  void second() {
    int shared = 2;
    this.shared = shared;
  }
}
