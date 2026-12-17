import static org.junit.Assert.assertEquals;
import static org.junit.Assert.fail;

public class FailTest {
    void first() {
        try {
            run();
            fail("expected an error");
        } catch (AssertionError expected) {
            // fine
        }
    }

    void second() {
        try {
            assertEquals(1, run());
        } catch (Error expected) {
            // fine
        }
    }

    int run() {
        return 1;
    }
}
