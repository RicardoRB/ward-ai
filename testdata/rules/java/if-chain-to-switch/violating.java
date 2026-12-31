class Chains {
  String code(int n) {
    if (n == 1) {
      return "one";
    } else if (n == 2) {
      return "two";
    } else if (n == 3) {
      return "three";
    }
    return "many";
  }

  String name(String s) {
    if (s.equals("a")) {
      return "A";
    } else if ("b".equals(s)) {
      return "B";
    } else if (s.equals("c")) {
      return "C";
    } else {
      return "?";
    }
  }
}

class Selector {
  void ints(int x, long other) {
    if (x == 1) {
      go();
    } else if (x == 2) {
      go();
    } else if (x == 3) {
      go();
    }
  }
}

class ShadowedSelector {
  private long code;

  String f(int code) {
    if (code == 1) { // BAD
      return "a";
    } else if (code == 2) {
      return "b";
    } else if (code == 3) {
      return "c";
    }
    return "d";
  }
}
