class Stubs {
  void run(Service service) {
    Mockito.when(service.plain()).thenThrow(new Exception("x"));
    Mockito.doThrow(new Exception("y")).when(service).plain();
    Mockito.when(service.plain()).thenThrow(new Exception("a"), new IllegalStateException("b"));
    Mockito.when(service.plain()).thenThrow(Exception.class);
  }
}
