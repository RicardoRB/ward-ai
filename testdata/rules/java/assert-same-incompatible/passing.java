import org.junit.Assert;

class AssertSameIncompatiblePassing {
  void test(Object any, String name, CharSequence text, Integer count, int plain) {
    Assert.assertSame(any, name);
    Assert.assertSame(text, name);
    Assert.assertSame(name, name);
    Assert.assertSame(count, plain);
    Assert.assertEquals(name, count);
  }
}
