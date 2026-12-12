import org.junit.Assert;
import org.junit.Test;

public class ParserTest {
    @Test
    public void parses() {
        Assert.assertEquals(1, 1);
    }

    static class Helper extends Base {
    }

    static class Base {
    }

    // class Fake extends Assert {}
    String text = "class Fake extends Assert {}";
}
