class StubsPassing {
  void run(Service service) {
    Mockito.when(service.plain()).thenThrow(new IllegalStateException("x"));
    Mockito.when(service.read()).thenThrow(new IOException("y"));
    Mockito.when(service.read()).thenThrow(new FileNotFoundException("z"));
    Mockito.when(service.unknown()).thenThrow(new Exception("w"));
    Mockito.doThrow(new IOException("v")).when(service).read();
    Mockito.doThrow(new Exception("u")).when(service).unknown();
    other.when(service.plain()).thenThrow(new Exception("t"));
    Mockito.when(service.read()).thenThrow(IOException.class);
  }
}
