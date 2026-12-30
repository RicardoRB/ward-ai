import static org.junit.Assert.assertEquals;

import org.junit.Test;

public class ParserTest {
  @Test
  public void rejectsEmpty() {
    try {
      parse("");
    } catch (IllegalArgumentException expected) {
    }
  }

  @Test
  public void checksMessage() {
    try {
      parse("");
    } catch (IllegalArgumentException e) {
      assertEquals("empty", e.getMessage());
    }
  }

  @Test
  public void assertsBeforeTheCall() {
    try {
      assertEquals(1, 1);
      parse("");
    } catch (IllegalArgumentException e) {
      assertEquals("empty", e.getMessage());
    }
  }

  void parse(String text) {}
}

class ReturnsTest {
  @Test
  public void returnsWithoutFailing() {
    try {
      parse("");
    } catch (IllegalArgumentException expected) {
      return;
    }
  }

  void parse(String text) {}
}

class FailsOnlySometimes {
  @Test
  public void maybe() {
    try { // BAD
      parse("");
    } catch (IllegalArgumentException expected) {
      return;
    }
    if (strict()) {
      fail();
    }
  }
}
