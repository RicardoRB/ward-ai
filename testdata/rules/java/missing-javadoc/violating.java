/** The file documents itself. */
public class Undocumented {
  public int size() {
    return 0;
  }
}
/** A test class with a helper. */
public class HelperTest {
  public void helper() {
  }

  @BeforeEach
  public void prepare() {
  }
}
/** Another annotation written in full. */
public class Deprecation {
  @java.lang.Deprecated
  public void old() {
  }
}

/** A project annotation of the same name. */
public class Own {
  @com.example.Override
  public void one() {}

  @com.example.Test
  public void two() {}

  /** Runs. */
  public void run() {
    new Object() {};
  }

  public void afterAnonymous() {}

  /** Member class. */
  public static class Member {
    public void member() {}
  }
}
