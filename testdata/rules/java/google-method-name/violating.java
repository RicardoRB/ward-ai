class Work {
  void DoWork() {
  }
  void do_work() {
  }
}
class ParserTest {
  @Test
  void parsesText_EmptyInput() {
  }
  @Test
  void parsesText__emptyInput() {
  }
  @BeforeEach
  void set_state() {
  }
  void testParse_helper() {
  }
}
class LegacyTest extends TestCase {
  public void check_state() {
  }
}

class NotVersions {
  void guava_33() {
  }
  void guava33_x() {
  }
  void guava33__4() {
  }
  @Deprecated
  void old_work() {
  }
}

class Versions {
  void guava_33_4() {
  }
}

final class OwnOverride {
  @com.example.Override
  void Own_HTTPName() {}
}
