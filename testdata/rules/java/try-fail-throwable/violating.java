final class T {
  void run() {
    try {
      fail();
    } catch (Throwable t) {
    }
  }
}

final class Ignored {
  void present() {
    try { // hit
      fail();
    } catch (Throwable t) {
      assertNotNull(t);
    }
  }

  void other(Object value) {
    try { // hit
      fail();
    } catch (Throwable t) {
      assertEquals(1, value);
    }
  }
}

class Sometimes {
  void conditional(boolean verbose) throws Throwable {
    try { // hit
      go();
      fail();
    } catch (Throwable t) {
      if (verbose) {
        throw t;
      }
    }
  }
}
