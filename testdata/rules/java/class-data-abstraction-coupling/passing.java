class Passing {
  void run() {
    Object a = new A1();
    Object b = new A2();
  }
}

class Arrays {
  void run() {
    Object a = new A1[1];
    Object b = new A2[] {};
    Object c = new A3[2][];
    Object d = new A4[] {null};
    Object e = new A5[0];
    Object f = new A6[0];
    Object g = new A7[0];
    Object h = new A8[0];
  }
}
