import org.junit.Before;
import org.junit.Test;

final class CounterTest {
  @Test
  public void countsUp() {
  }

  @Before
  public void setUp() {
  }
}

final class CalledByTestsTest {
  @org.junit.Test
  public void countsUp() {
    setUp();
  }

  private void setUp() {
  }
}

class LedgerBase {
  @org.junit.Before
  public void setUp() {
  }
}

final class LedgerTest extends LedgerBase {
  @org.junit.Test
  public void adds() {
  }

  @Override
  public void setUp() {
  }
}

final class ExternalBaseTest extends RemoteFixture {
  @org.junit.Test
  public void adds() {
  }

  @Override
  public void setUp() {
  }
}

final class OldStyleTest extends junit.framework.TestCase {
  @org.junit.Test
  public void adds() {
  }

  protected void setUp() {
  }
}
