import junit.framework.TestCase;

public class SizeTest extends TestCase {
  public void testSize() {
    assertEquals(1.5, size());
    assertEquals(size(), 2.5f);
  }
}
