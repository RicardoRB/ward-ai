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

final class NoneExpected {
  void parses() {
    try {
      parse("");
    } catch (IllegalArgumentException e) {
      fail();
    }
  }

  void parsesOrSaysWhy() {
    try {
      parse("");
    } catch (IllegalArgumentException e) {
      if (strict()) {
        assertInstanceOf(IOException.class, e.getCause());
      } else {
        fail("no exception expected");
      }
    }
  }

  void finishes() throws Exception {
    try {
      submit();
    } finally {
      if (!pool.awaitTermination(1, SECONDS)) {
        fail("did not finish");
      }
    }
  }
}

final class Resource {
  void reads() throws Exception {
    try (InputStream in = open()) {
      in.read();
    } catch (IOException e) {
      fail("no");
    }
  }

  void unreached() throws Exception {
    try (InputStream in = open()) {
      fail("unreachable");
    }
  }
}
