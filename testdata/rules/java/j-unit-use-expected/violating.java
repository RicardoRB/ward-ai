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
