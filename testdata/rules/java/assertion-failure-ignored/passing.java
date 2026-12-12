import static org.junit.Assert.assertEquals;
import static org.junit.Assert.fail;

public class FailTest {
    void first() {
        try {
            run();
            fail("expected an exception");
        } catch (IllegalStateException expected) {
            // fine
        }
    }

    void second() {
        try {
            run();
        } catch (AssertionError expected) {
            // fine
        }
    }

    void third() {
        assertEquals(1, run());
        try {
            run();
        } catch (Error expected) {
            // fine
        }
    }

    void text() {
        // try { fail(); } catch (AssertionError e) {}
        String line = "try { fail(); } catch (AssertionError e) {}";
    }

    int run() {
        return 1;
    }
}
