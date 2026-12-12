import org.mockito.Mock;

class ServiceTest {
    @Mock
    static Service service;

    @Mock private static Service other;

    interface Service {
    }
}
