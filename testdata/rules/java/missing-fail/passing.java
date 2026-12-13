import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;
import static org.junit.Assert.fail;

import org.junit.Test;

public class ParserTest {
  @Test
  public void rejectsEmpty() {
    try {
      parse("");
      fail();
    } catch (IllegalArgumentException expected) {
    }
  }

  @Test
  public void checksMessage() {
    try {
      parse("");
      fail("expected an exception");
    } catch (IllegalArgumentException e) {
      assertEquals("empty", e.getMessage());
    }
  }

  @Test
  public void cleansUp() {
    try {
      parse("x");
    } catch (IllegalArgumentException e) {
      log(e);
    }
  }

  @Test
  public void flagsTheThrow() {
    boolean threw = false;
    try {
      parse("");
    } catch (IllegalArgumentException e) {
      threw = true;
      assertEquals("empty", e.getMessage());
    }
    assertTrue(threw);
  }

  @Test
  public void assertsWhenNothingIsThrown() {
    try {
      parse("");
      assertEquals(1, 2);
    } catch (IllegalArgumentException e) {
      assertEquals("empty", e.getMessage());
    }
  }

  void log(Exception e) {}

  void parse(String text) {}
}

final class QuotedTry {
  // try { parse(""); } catch (IllegalArgumentException expected) { }
  private String quoted = "try { parse(\"\"); } catch (IllegalArgumentException expected) { }";
}
