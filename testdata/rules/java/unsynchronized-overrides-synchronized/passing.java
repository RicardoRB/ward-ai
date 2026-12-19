class Counter {
  synchronized void add(int amount) {}

  void plain() {}

  static synchronized void shared() {}
}

class SafeCounter extends Counter {
  @Override
  synchronized void add(int amount) {}

  void plain() {}

  void add(String label) {}

  static void shared() {}
}
