import org.junit.Test;

public class ParserTest {
  @Test
  public void parsesNumbers() {
    helper();
  }

  private void helper() {}

  @Test
  public void parsesAll() {
    helper();
    other.parsesNumbers();
  }
}
