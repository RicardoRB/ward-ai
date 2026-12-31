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

class NoSelector {
  private double ratio;

  void longs(long x) {
    if (x == 1) {
      go();
    } else if (x == 2) {
      go();
    } else if (x == 3) {
      go();
    }
  }

  void boxed(Float y) {
    if (y == 1) {
      go();
    } else if (y == 2) {
      go();
    } else if (y == 3) {
      go();
    }
  }

  void local() {
    boolean z = ready();
    if (z == 1) {
      go();
    } else if (z == 2) {
      go();
    } else if (z == 3) {
      go();
    }
  }

  void field() {
    if (ratio == 1) {
      go();
    } else if (ratio == 2) {
      go();
    } else if (ratio == 3) {
      go();
    }
  }
}
