final class ParserTest {
  void rejectsEmpty() {
    try {
      parse("");
      fail("expected an exception");
    } catch (IllegalArgumentException expected) {
      assertTrue(true);
    }
  }
}

final class Unread {
  void rejects() {
    try {
      parse("");
      fail();
    } catch (IllegalArgumentException e) {
    }
  }
}

final class TypeOnly {
  void rejects() {
    try {
      parse("");
      fail();
    } catch (RuntimeException e) {
      assertInstanceOf(IllegalArgumentException.class, e);
    }
  }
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

  void cause() {
    try {
      parse("");
      fail();
    } catch (RuntimeException e) {
      assertInstanceOf(IOException.class, e.getCause());
    }
  }

  void identity(RuntimeException thrown) {
    try {
      parse("");
      fail();
    } catch (RuntimeException e) {
      assertSame(thrown, e);
    }
    assertTrue(closed());
  }
}

final class ResourceExpects {
  void rejects() {
    try (InputStream in = open()) {
      in.read();
      fail("no");
    } catch (IOException e) {
    }
  }
}
