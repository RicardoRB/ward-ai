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

class Ways {
  static boolean covers(int low, int high) {
    return low < high;
  }

  static boolean covers(long low, long high) {
    return low < high;
  }

  static boolean holds(int low, int high) {
    return low < high;
  }

  boolean otherMethod(int low, int high) {
    return holds(low, high) || covers(high, low);
  }

  boolean otherOverload(int low, int high) {
    return covers((long) low, (long) high) || covers(high, low);
  }

  boolean otherArguments(int low, int high, int top) {
    return covers(low, top) || covers(high, low);
  }

  boolean straightElsewhere(int low, int high) {
    return covers(high, low);
  }

  boolean straight(int low, int high) {
    return covers(low, high);
  }
}

class Mislabelled {
  static int span(int low, int high) {
    return high - low;
  }

  int oneLabel(int low, int high) {
    return span(/* low= */ high, low);
  }

  int wrongLabels(int low, int high) {
    return span(/* high= */ high, /* low= */ low);
  }
}

class OldLabels {
  static int span(int low, int high) {
    return high - low;
  }

  int labelledAsBefore(int low, int high) {
    return span(/* high */ high, /* low */ low) + span(high, /* high= */ low);
  }
}
