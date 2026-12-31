final class Sample {
  void run(java.lang.Thread r, Object list) throws Exception {
    r.run();
  }
}

final class Starter {
  static final class Worker extends Thread {
    void kick() {
      super.run();
    }

    @Override
    public void run() {
      new Thread().run();
    }
  }
}

final class Other {
  static final class Worker extends Thread {
    private final Thread next = new Thread();

    @Override
    public void run() {
      next.run();
    }

    public void launch() {
      super.run();
    }
  }
}
