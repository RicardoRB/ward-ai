class Builders {
  void a(StringBuilder sb) {
    sb.append('a');
    sb.append("ab");
  }
  String wardText4 = "sb.append(\"c\")";
  // sb.append("c");
}

class Visitor {
  private final StringBuilder out = new StringBuilder();

  void head(String name) {
    if (name.equals("li")) append("\n");
    else append(" ");
  }

  private void append(String text) {
    out.append(text);
  }
}
