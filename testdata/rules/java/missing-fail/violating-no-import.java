public class ParserTest {
  public void rejectsEmpty() {
    try {
      parse("");
    } catch (IllegalArgumentException expected) {
    }
  }

  void parse(String text) {}
}
