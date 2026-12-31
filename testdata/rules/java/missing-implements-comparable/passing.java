class Passing implements Comparable<Passing> {
  public int compareTo(Passing other) {
    return 0;
  }
}

class Derived extends Base {
  int compareTo(Derived other) {
    return 0;
  }
}

class Statics {
  static int compareTo(Statics other) {
    return 0;
  }
}

class Shapes {
  int compareTo(Shapes first, Shapes second) {
    return 0;
  }

  boolean compareTo(Shapes other) {
    return true;
  }

  // int compareTo(Shapes other) { return 0; }
  String note = "int compareTo(Shapes other) { return 0; }";
}

class OfAnother {
  public int compareTo(String other) {
    return 0;
  }
}

class Hidden {
  private int compareTo(Hidden other) {
    return 0;
  }
}
