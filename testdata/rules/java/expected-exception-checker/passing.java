import org.junit.Test;
import org.junit.rules.ExpectedException;

public class ListTest {
    @Test
    public void rejects() {
        org.junit.Assert.assertThrows(IllegalStateException.class, this::run);
    }

    @Test
    public void other() {
        thrown.expectMessage("x");
        // thrown.expect(IllegalStateException.class);
        String text = "thrown.expect(IllegalStateException.class)";
        thrown.verify();
    }

    ExpectedException thrown;

    void run() {
    }
}

class LastCall {
    ExpectedException thrown;

    public void last() {
        thrown.expect(IndexOutOfBoundsException.class);
        thrown.expectMessage("x");
        run();
    }

    void run() {
    }
}
