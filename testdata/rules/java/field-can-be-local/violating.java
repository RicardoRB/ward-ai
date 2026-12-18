class Parser {
  private StringBuilder buffer;

  String parse(String input) {
    buffer = new StringBuilder();
    buffer.append(input);
    return buffer.toString();
  }
}
