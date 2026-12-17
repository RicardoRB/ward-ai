import org.mockito.Mock;

class ServiceTest {
    @Mock
    Service service;

    static Service shared;

    @Mock private Service other;

    // @Mock static Service commented;
    String text = "@Mock static Service quoted;";

    interface Service {
    }
}
