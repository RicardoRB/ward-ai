class Counter {
  synchronized void add(int amount) {}

  synchronized int total() {
    return 0;
  }
}

class FastCounter extends Counter {
  @Override
  void add(int amount) {}
}

class Partly extends Counter {
  @Override
  void add(int amount) {
    amount++;
    super.add(amount);
  }
}

class Base2 {
  public synchronized void put(int a, int b) {}

  public void put(int a) {}

  public synchronized int get(int a) {
    return a;
  }
}

class OtherArguments extends Base2 {
  @Override
  public int get(int a) { // BAD
    return super.get(a + 1);
  }

  @Override
  public void put(int a, int b) { // BAD
    super.put(b, a);
  }
}
