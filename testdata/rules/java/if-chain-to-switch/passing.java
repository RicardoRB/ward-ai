class Chains {
  String two(int n) {
    if (n == 1) {
      return "one";
    } else if (n == 2) {
      return "two";
    }
    return "many";
  }

  String mixed(int n, int m) {
    if (n == 1) {
      return "one";
    } else if (m == 2) {
      return "two";
    } else if (n == 3) {
      return "three";
    }
    return "many";
  }

  String ranges(int n) {
    if (n < 1) {
      return "low";
    } else if (n < 2) {
      return "mid";
    } else if (n < 3) {
      return "high";
    }
    return "max";
  }
}
