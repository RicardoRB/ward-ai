import junit.framework.TestCase;
import org.junit.Test;

public class OldStyleTest extends TestCase {
    public void testParses() {
    }
}

class NewStyleTest {
    @Test
    public void parses() {
    }
}

class OtherTest extends Base {
    @Test
    public void parses() {
    }
}

class Base {
}
