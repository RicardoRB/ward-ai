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

final class PassedByFail {
  void throwable() {
    try { // hit
      fail();
    } catch (Throwable t) {
      assertTrue(t instanceof Throwable);
    }
  }

  void error() {
    try { // hit
      fail();
    } catch (Throwable t) {
      assertTrue(t instanceof Error);
    }
  }

  void sameClass() {
    try { // hit
      fail();
    } catch (Throwable t) {
      assertEquals(AssertionError.class, t.getClass());
    }
  }

  void instance() {
    try { // hit
      fail();
    } catch (Throwable t) {
      assertInstanceOf(java.lang.AssertionError.class, t);
    }
  }

  void fluent() {
    try { // hit
      fail();
    } catch (Throwable t) {
      assertThat(t).isNotNull().isInstanceOf(Throwable.class);
    }
  }

  void matcher() {
    try { // hit
      fail();
    } catch (Throwable t) {
      assertThat(t, instanceOf(Error.class));
    }
  }

  void present() {
    try { // hit
      fail();
    } catch (Throwable t) {
      assertTrue(t != null);
    }
  }
}
