import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.ExpectedException;

public class ListTest {
    @Rule
    public ExpectedException thrown = ExpectedException.none();

    @Test
    public void rejects() {
        thrown.expect(IllegalStateException.class);
        run();
        run();
    }

    void run() {
    }
}

class TwoExpects {
  ExpectedException thrown;

  public void both() {
    thrown.expect(IllegalStateException.class); // BAD
    first();
    thrown.expect(IllegalStateException.class); // BAD
    second();
  }

  public void compound() {
    thrown.expect(IllegalStateException.class); // BAD
    {
      first();
      second();
    }
  }
}
