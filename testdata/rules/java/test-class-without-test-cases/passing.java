import org.junit.jupiter.api.Test;

class ParserTest {
  @Test
  void parses() {}
}

class Facts implements FactTest {
  void helper() {}
}

class SlowParserTest extends ParserTest {
  void helper() {}
}

class TypedParserTest extends base.GenericParserTests<String> implements Runnable {
  public void run() {}
}

class ClassNamesTest {
  @interface ArchTest {}
  interface Rule {}

  @ArchTest Rule namesShouldBeAbstract = new Rule() {};
}

final class QuotedJavaTestClassWithoutTestCases {
  // class ParserTest {
  private String quoted = "class ParserTest {";
}

abstract class BaseTests {}
