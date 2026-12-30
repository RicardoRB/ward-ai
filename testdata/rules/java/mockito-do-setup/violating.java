import org.mockito.Mockito;

class T {
    void run() {
        doReturn(1).when(service).count();
    }
}

class PlainStubs {
    void plain(List<String> other, List<String> mock) {
        when(other.get(0)).thenThrow(new RuntimeException());
        doReturn("c").when(mock).get(0);
    }
}
