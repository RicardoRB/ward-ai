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

final class ExternalBaseTest extends RemoteFixture {
  @org.junit.Test
  public void adds() {
  }

  @Override
  public void setUp() { // hit
  }
}

final class NestedCallerTest {
  @org.junit.Test
  public void adds() {
  }

  private void setUp() { // hit
  }

  static final class Other {
    @org.junit.Test
    public void adds() {
      setUp();
    }

    @org.junit.Before
    public void setUp() {
    }
  }
}

class TestCase {
}

final class OwnBaseTest extends TestCase {
  @org.junit.Test
  public void adds() {
  }

  public void setUp() { // hit
  }
}
