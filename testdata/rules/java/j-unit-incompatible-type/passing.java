import org.junit.Assert;

class JUnitIncompatibleTypePassing {
  void test(Object any, String name, CharSequence text, Integer count, int plain) {
    Assert.assertEquals(any, name);
    Assert.assertEquals(text, name);
    Assert.assertEquals(name, name);
    Assert.assertEquals(count, plain);
    Assert.assertSame(name, count);
  }
}
