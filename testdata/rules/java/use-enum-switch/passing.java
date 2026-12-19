class EnumChainPassing {
  enum Color { RED, GREEN, BLUE }

  String single(Color c) {
    if (c == Color.RED) {
      return "red";
    } else {
      return "other";
    }
  }

  String differentOperands(Color c, Color d) {
    if (c == Color.RED) {
      return "red";
    } else if (d == Color.GREEN) {
      return "green";
    }
    return "other";
  }

  String elseNotCompared(Color c, boolean flag) {
    if (c == Color.RED) {
      return "red";
    } else if (flag) {
      return "flag";
    }
    return "other";
  }

  String notEnum(String s) {
    if (s.equals("a")) {
      return "a";
    } else if (s.equals("b")) {
      return "b";
    }
    return "other";
  }

  String switched(Color c) {
    switch (c) {
      case RED:
        return "red";
      default:
        return "other";
    }
  }
}
