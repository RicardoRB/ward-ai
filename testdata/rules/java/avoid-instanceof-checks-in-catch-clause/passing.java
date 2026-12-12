class Handler {
  void run() {
    try {
      step();
    } catch (IllegalStateException e) {
      recover();
    }
  }

  void step() {}
  void recover() {}
  String wardText19 = "try { run(); } catch (Exception e) { if (e instanceof Foo) {} }";
  // try { run(); } catch (Exception e) { if (e instanceof Foo) {} }
}
