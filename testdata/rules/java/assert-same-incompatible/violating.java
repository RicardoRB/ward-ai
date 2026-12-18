import org.junit.Assert;

class AssertSameIncompatibleTest {
  void test(String name, Integer count, Long total) {
    Assert.assertSame(name, count);
    Assert.assertSame("message", count, total);
  }
}
