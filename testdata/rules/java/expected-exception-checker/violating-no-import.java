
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
