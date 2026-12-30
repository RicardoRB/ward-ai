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

final class ExternalBaseTest extends RemoteFixture {
  @org.junit.Test
  public void adds() {
  }

  @Override
  public void tearDown() { // hit
  }
}

final class NestedCallerTest {
  @org.junit.Test
  public void adds() {
  }

  private void tearDown() { // hit
  }

  static final class Other {
    @org.junit.Test
    public void adds() {
      tearDown();
    }

    @org.junit.After
    public void tearDown() {
    }
  }
}

class TestCase {
}

final class OwnBaseTest extends TestCase {
  @org.junit.Test
  public void adds() {
  }

  public void tearDown() { // hit
  }
}
