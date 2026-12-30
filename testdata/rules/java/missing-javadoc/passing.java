/** Documents the class. */
public class Documented {
  /** Documents the size. */
  @SuppressWarnings("unused")
  public int size() {
    return 0;
  }

  @Override
  public String toString() {
    return "Documented";
  }
}
/** Tests in public methods. */
public class PublicTest {
  @Test
  public void readsAnEmptyFile() {
  }

  @ParameterizedTest
  @ValueSource(strings = "a")
  public void readsText(String text) {
  }
}

/** Writes the annotation in full. */
public class Qualified {
  @java.lang.Override
  public int hashCode() {
    return 1;
  }

  @org.junit.jupiter.api.Test
  public void readsNothing() {}
}

/** Keeps its helpers local. */
public class Locals {
  /** Runs. */
  public void run() {
    Object o =
        new Object() {
          public void helper() {}
        };
  }
}
