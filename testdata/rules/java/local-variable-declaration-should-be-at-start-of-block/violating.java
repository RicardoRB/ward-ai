class Violating {
  void run() {
    int a = 1;
    int b;
    go();
    int c;
  }
  void go() {
  }
}

class Late extends Violating {
  Late() {
    super();
    go();
    int x;
  }
}

class AfterCall {
  AfterCall() {
    super();
    go();
    int late; // BAD
  }
}
