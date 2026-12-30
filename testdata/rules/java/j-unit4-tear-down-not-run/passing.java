import org.junit.After;
import org.junit.Test;

final class CounterTest {
  @Test
  public void countsUp() {
  }

  @After
  public void tearDown() {
  }
}

final class CalledByTestsTest {
  @org.junit.Test
  public void countsUp() {
    tearDown();
  }

  private void tearDown() {
  }
}

class LedgerBase {
  @org.junit.After
  public void tearDown() {
  }
}

final class LedgerTest extends LedgerBase {
  @org.junit.Test
  public void adds() {
  }

  @Override
  public void tearDown() {
  }
}

final class ExternalBaseTest extends RemoteFixture {
  @org.junit.Test
  public void adds() {
  }

  @Override
  public void tearDown() {
  }
}

final class OldStyleTest extends junit.framework.TestCase {
  @org.junit.Test
  public void adds() {
  }

  protected void tearDown() {
  }
}
