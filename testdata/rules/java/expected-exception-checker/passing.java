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
