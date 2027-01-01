class Violating {
  void run(int n) {
    int i = 0;
    while (i < n) {
      go();
    }
    for (int j = 0; j < n;) {
      go();
    }
  }
  void go() {
  }
}

class Unfilled {
  void f() {
    int[] count = {0};
    while (count[0] < 1) {
    }
  }
}

class Unreachable {
  void processes(int n) {
    int[] a = new int[4];
    int i = 0;
    while (i < n && a[i] != 0) {
      process(a[i]);
    }
  }

  void logs() {
    int[] a = {1};
    int i = 0;
    while (a[i] == 1) {
      log("x");
    }
  }

  void received(int[] a, int n) {
    int i = 0;
    while (i < n && a[i] != 0) {
      process(a[i]);
    }
  }

  void taken(String word) {
    char[] letters = word.toCharArray();
    int i = 0;
    while (letters[i] == ' ') {
      log("blank");
    }
  }
}
