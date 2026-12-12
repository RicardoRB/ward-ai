class Strings {
  String a(int n) {
    return "x" + n;
  }
  String c() {
    return Integer.toString(3);
  }
  String wardText0 = "\"\" + x";
  // String wardComment0 = "" + x;
  String wardBlock0 = """
      y + ""
      """;
}

final class LiteralJoin {
  String join(String name) {
    return "" + "prefix " + name;
  }
}
