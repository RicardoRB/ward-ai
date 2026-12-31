final class T {
  void run() {
    try {
      fail();
    } catch (AssertionError e) {
    }
    try {
      fail();
      call();
    } catch (Throwable t) {
    }
  }
}

final class QuotedJavaTryFailThrowable {
  // try {
  private String quoted = "try {";
}

final class Inspected {
  void type() {
    try {
      go();
      fail();
    } catch (Throwable t) {
      assertEquals(IllegalStateException.class, t.getClass());
    }
  }

  void kind() {
    try {
      go();
      fail();
    } catch (Throwable t) {
      assertTrue(t instanceof IllegalStateException);
    }
  }

  void passedOn() throws Throwable {
    try {
      go();
      fail();
    } catch (Throwable t) {
      throw t;
    }
  }
}

final class Told {
  void excluded() {
    try {
      go();
      fail();
    } catch (Throwable t) {
      assertFalse(t instanceof AssertionError);
    }
  }

  void fluent() {
    try {
      go();
      fail();
    } catch (Throwable t) {
      assertThat(t).isInstanceOf(IllegalStateException.class);
    }
  }

  void message() {
    try {
      go();
      fail();
    } catch (Throwable t) {
      assertEquals("boom", t.getMessage());
    }
  }
}
