import org.junit.After;
import org.junit.Before;

public class FullTest {
    private int value;

    @Before
    public void setUp() {
        value = 1;
    }

    @After
    @Override
    public void tearDown() {
    }

    public void helper() {
    }

    String text = "@Before public void setUp() {}";
}
