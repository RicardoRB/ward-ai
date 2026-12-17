import org.mockito.Mockito;

class T {
    void run() {
        doReturn(1).when(service).count();
    }
}
