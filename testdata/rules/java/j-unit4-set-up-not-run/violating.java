import org.junit.Test;

final class CounterTest {
  @Test
  public void countsUp() {
  }

  public void setUp() {
  }
}

final class UnusedHelperTest {
  @org.junit.Test
  public void countsUp() {
  }

  private void setUp() {
  }
}

class PlainBase {
  public void setUp() {
  }
}

final class PlainChildTest extends PlainBase {
  @org.junit.Test
  public void adds() {
  }

  @Override
  public void setUp() {
  }
}

final class UnmarkedExternalTest extends RemoteFixture {
  @org.junit.Test
  public void adds() {
  }

  public void setUp() {
  }
}
