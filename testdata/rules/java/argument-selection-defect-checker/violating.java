class Area {
  static int span(int low, int high) {
    return high - low;
  }

  int swapped(int low, int high) {
    return span(high, low);
  }

  int onFields() {
    int low = 1;
    int high = 9;
    return Area.span(high, low);
  }
}
