class SampleTest {
  void run() {
    try {
      work();
    } catch (Exception failure) {
      fail("unexpected");
    }
    try {
      work();
    } catch (RuntimeException failure) {
      Assert.fail();
    }
  }
}
