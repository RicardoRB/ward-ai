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
