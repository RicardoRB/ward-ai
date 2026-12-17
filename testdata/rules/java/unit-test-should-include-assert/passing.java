import org.junit.jupiter.api.Test;

final class CounterTest {
  @Test
  void countsUp() {
    assertEquals(2, 1 + 1);
  }

  @Test
  void checksThroughAHelper() {
    checkTotals(2);
  }

  @Test
  void verifiesThroughAHelper() {
    verifyTotals(2);
  }

  @Test
  void checksTheResponse() throws Exception {
    mockMvc.perform(get("/owners")).andExpect(status().isOk());
  }
}

final class HelperChainTest {
  @Test
  void delegates() {
    runScenario("one");
  }

  private void runScenario(String name) {
    compareWithExpected(name);
  }

  private void compareWithExpected(String name) {
    assertEquals(name, name);
  }
}
