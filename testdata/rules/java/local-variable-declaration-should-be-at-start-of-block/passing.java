class Passing {
  void run() {
    int a;
    int b;
    a = 1;
    b = 2;
    var c = 3;
    go();
  }
  void go() {
  }
}

class Built extends Passing {
  Built() {
    super();
    int x;
    x = 1;
  }

  Built(int ignored) {
    this();
    int y;
    y = 1;
  }
}
