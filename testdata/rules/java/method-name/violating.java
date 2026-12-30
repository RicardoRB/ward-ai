final class Naming {
  int Do_It() {
    return 0;
  }
}

final class Keeps {
  @Deprecated
  void to_text() {}
}

final class Outer extends Base {
  @Override
  public void run() {
    Runnable task = new Runnable() {
      void Inner_Step() {}
    };
  }
}
