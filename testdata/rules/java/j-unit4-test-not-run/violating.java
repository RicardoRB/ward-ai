import org.junit.Test;

final class CounterTest {
  public void testCounts() {
  }
}

@RunWith(JUnit4.class)
final class RunnerTest extends TestCase {
  public void testBalance() {
  }
}

final class MixedTest extends BaseTest {
  @Test
  public void counts() {
  }

  public void testTotals() {
  }
}
