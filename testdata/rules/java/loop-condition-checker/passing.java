class Passing {
  void run(int n) {
    int i = 0;
    while (i < n) {
      i++;
    }
    for (int j = 0; j < n; j++) {
      go();
    }
    while (i > 0) {
      go();
      break;
    }
    while (this.count < n) {
      go();
    }
  }
  int count;
  void go() {
  }

  void countDown(int n) {
    int left = n;
    while (--left >= 0) {
      go();
    }
    for (int k = n; --k >= 0;) {
      go();
    }
    int seen = 0;
    while (seen++ < n) {
      go();
    }
  }
}

class Filled {
  void f() {
    int[] count = {0};
    while (count[0] < 1) {
      fill(count);
    }
  }
}

class OutOfReach {
  int[] field = {1};

  void parameter(int[] a) {
    while (a[0] == 1) {
      log("x");
    }
  }

  void member() {
    int i = 0;
    while (field[i] == 1) {
      log("x");
    }
  }

  void taken() {
    int[] a = load();
    while (a[0] == 1) {
      log("x");
    }
  }

  void handedOver(int[] a, int i) {
    while (a[i] == 0) {
      fill(a);
    }
  }

  void aliased() {
    int[] a = new int[1];
    int[] q = a;
    while (a[0] == 0) {
      fill(q);
    }
  }

  void captured() {
    int[] a = new int[1];
    Runnable r = () -> a[0]++;
    while (a[0] == 0) {
      r.run();
    }
  }
}
