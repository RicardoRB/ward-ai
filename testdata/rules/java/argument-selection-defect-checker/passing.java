class Area {
  static int span(int low, int high) {
    return high - low;
  }

  int inOrder(int low, int high) {
    return span(low, high);
  }

  int otherNames(int first, int second) {
    return span(second, first);
  }

  int oneMatching(int low, int other) {
    return span(other, low);
  }

  int expressions(int low, int high) {
    return span(high + 1, low - 1);
  }
}

class Same {
  static int pair(int value, int value2) {
    return value + value2;
  }

  int again(int value, int value2) {
    return pair(value, value2);
  }
}

class Symmetry {
  static boolean covers(int low, int high) {
    return low < high;
  }

  boolean either(int low, int high) {
    return covers(low, high) || covers(high, low);
  }

  boolean both(int low, int high) {
    boolean reversed = Symmetry.covers(high, low);
    return reversed && covers(low, high);
  }
}

class Labelled {
  static int span(int low, int high) {
    return high - low;
  }

  int reversed(int low, int high) {
    return span(/* low= */ high, /* high= */ low);
  }

  int trailing(int low, int high) {
    return span(high /* low */, low /* high */);
  }
}
