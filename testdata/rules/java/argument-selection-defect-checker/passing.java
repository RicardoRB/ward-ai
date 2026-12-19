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
