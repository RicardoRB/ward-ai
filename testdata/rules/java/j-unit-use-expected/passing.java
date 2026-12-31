final class ParserTest {
  void rejectsEmpty() {
    assertThrows(IllegalArgumentException.class, () -> parse(""));
  }
}

final class Depth {
  int depth;
  int enter(Cursor cursor) {
    try {
      if (depth > 3) {
        throw cursor.fail("too deep");
      }
      return 1;
    } finally {
      depth--;
    }
  }
  interface Cursor {
    RuntimeException fail(String message);
  }
  String wardText207 = "try { run(); fail(); } catch (Exception e) {}";
  // try { run(); fail(); } catch (Exception e) {}
}

final class Reads {
  void message() {
    try {
      parse("");
      fail();
    } catch (IllegalArgumentException e) {
      assertEquals("x", e.getMessage());
    }
  }

  void noneExpected() {
    try {
      parse("");
    } catch (IllegalArgumentException e) {
      fail();
    }
  }
}

final class Cause {
  void wraps() {
    try {
      parse("");
      fail();
    } catch (RuntimeException e) {
      assertInstanceOf(IOException.class, e.getCause());
    }
  }
}
