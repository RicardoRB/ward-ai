import org.junit.Before;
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

class FixtureTest {
  @Test
  public void failsAfterTheStatement() {
    try {
      parse("");
    } catch (IllegalArgumentException expected) {
      return;
    }
    fail("no exception");
  }

  @Before
  public void setUp() {
    try {
      parse("");
    } catch (IllegalArgumentException expected) {
    }
  }

  @org.junit.After
  public void close() {
    try {
      parse("");
    } catch (IllegalArgumentException expected) {
    }
  }

  public void tearDown() {
    try {
      parse("");
    } catch (IllegalArgumentException expected) {
    }
  }

  public static void main(String[] args) {
    try {
      new ParserTest().parse("");
    } catch (IllegalArgumentException expected) {
    }
  }

  void parse(String text) {}
}
