final class T {
  Object run(Api api) {
    api.compute();
    Object used = api.compute();
    return used;
  }
}

final class U {
  void near(Api api, org.junit.rules.ExpectedException thrown) {
    thrown.expect(RuntimeException.class);
    api.compute();
    api.ignorable();
    try {
      api.compute();
    } catch (RuntimeException expected) {
    }
    assertEquals(1, run(() -> {
      api.compute();
    }));
  }
}

final class Homemade {
  static void assertThrows(Runnable body) {}

  static void fail() {}

  void run(Api api) {
    assertThrows(() -> { api.compute(); });
    org.junit.Assert.assertThrows(RuntimeException.class, () -> {
      api.compute();
      api.ignorable();
    });
    try {
      api.compute();
      fail();
    } catch (RuntimeException expected) {
    }
  }
}
