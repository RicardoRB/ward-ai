import junit.framework.TestCase;

public class SizeTest extends TestCase {
  public void testSize() {
    assertEquals(1.5, size(), 0.001);
    assertEquals("size", 1.5, size(), 0.001);
    assertEquals(1, count());
    assertEquals(name(), "x");
    // assertEquals(1.5, size());
    String text = "assertEquals(1.5, size())";
  }
}
