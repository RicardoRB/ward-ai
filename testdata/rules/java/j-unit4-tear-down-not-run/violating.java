import org.junit.Test;

final class CounterTest {
  @Test
  public void countsUp() {
  }

  public void tearDown() {
  }
}

final class UnusedHelperTest {
  @org.junit.Test
  public void countsUp() {
  }

  private void tearDown() {
  }
}

class PlainBase {
  public void tearDown() {
  }
}

final class PlainChildTest extends PlainBase {
  @org.junit.Test
  public void adds() {
  }

  @Override
  public void tearDown() {
  }
}

final class UnmarkedExternalTest extends RemoteFixture {
  @org.junit.Test
  public void adds() {
  }

  public void tearDown() {
  }
}
