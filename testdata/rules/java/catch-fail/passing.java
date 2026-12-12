class SampleTest {
  void run() {
    try {
      work();
    } catch (Exception failure) {
      log(failure);
    }
    try {
      work();
    } catch (Exception failure) {
      other.fail("x");
    }
    fail("outside of catch");
    // catch (Exception e) { fail(); }
    String text = "catch (Exception e) { fail(); }";
  }
}
