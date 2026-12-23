class Outer {
  void run(int n) {}
  void stop() {}

  class Own extends Base {
    void run(int n) {}

    void go() {
      run(1);
    }
  }

  class Other extends Base {
    void go() {
      run(1, 2);
      stop();
    }
  }
}

class Base {
  void run(int n) {}
}

class Shape {
  void draw(int n) {}

  class Direct extends Shape {
    void go() {
      draw(1);
    }
  }

  class Indirect extends Direct {
    void again() {
      draw(2);
    }
  }
}

class Holder {
  void run(int n) {}

  static class Nested extends Base {
    void go() {
      run(1);
    }
  }

  static class Between {
    class Deep extends Base {
      void go() {
        run(1);
      }
    }
  }

  interface Part {
    class Member extends Base {
      void go() {
        run(1);
      }
    }
  }
}
