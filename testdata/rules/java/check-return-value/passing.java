final class T {
  Object run(Api api) {
    api.ignorable();
    return api.compute();
  }

  void mocks(Api api) {
    Mockito.verify(api).compute();
    Mockito.doReturn(1).when(api).compute();
    api.nothing();
  }

  void throwing(Api api, org.junit.rules.ExpectedException thrown) {
    assertThrows(RuntimeException.class, () -> {
      api.compute();
    });
    try {
      api.compute();
      fail();
    } catch (RuntimeException expected) {
    }
    thrown.expect(RuntimeException.class);
    api.compute();
  }

  @Test(expected = RuntimeException.class)
  public void fails() {
    new Api().compute();
  }
}
