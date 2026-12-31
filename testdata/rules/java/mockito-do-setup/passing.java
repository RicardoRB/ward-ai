import org.mockito.Mockito;

class T {
    void run() {
        // doReturn(1).when(service).count();
        String s = "doReturn(1).when(service).count()";
        when(service.count()).thenReturn(1);
        doNothing().when(service).reset();
    }
}

class SpyStubs {
    @Spy List<String> watched;

    void spies(List<String> mock) {
        List<String> names = spy(new ArrayList<>());
        doReturn("a").when(names).get(0);
        doReturn("b").when(watched).get(0);
        when(mock.get(0)).thenThrow(new RuntimeException());
        doReturn("c").when(mock).get(0);
    }
}
