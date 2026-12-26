import org.junit.Assert;

class JUnitIncompatibleTypeTest {
  void test(String name, Integer count, Long total) {
    Assert.assertEquals(name, count);
    Assert.assertEquals("message", count, total);
  }
}
