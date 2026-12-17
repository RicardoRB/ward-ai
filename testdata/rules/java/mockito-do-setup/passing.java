import org.mockito.Mockito;

class T {
    void run() {
        // doReturn(1).when(service).count();
        String s = "doReturn(1).when(service).count()";
        when(service.count()).thenReturn(1);
        doNothing().when(service).reset();
    }
}
