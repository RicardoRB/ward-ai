class EnumChain {
  enum Color { RED, GREEN, BLUE }

  String name(Color c) {
    if (c == Color.RED) {
      return "red";
    } else if (c == Color.GREEN) {
      return "green";
    } else {
      return "other";
    }
  }

  String reversed(Color c) {
    if (Color.RED.equals(c)) {
      return "red";
    } else if (c.equals(Color.BLUE)) {
      return "blue";
    }
    return "other";
  }
}
