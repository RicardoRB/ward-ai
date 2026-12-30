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

class SpyElsewhere {
  void one() {
    Service shared = spy(new Service());
    check(shared);
  }

  void two() {
    Service shared = mock(Service.class);
    doReturn(1).when(shared).count(); // BAD
  }

  void three(Service a) {
    when(a.name()).thenThrow(new IllegalStateException());
    doReturn(1).when(a).count(); // BAD
  }

  void four() {
    Service b = mock(Service.class);
    when(b.count()).thenThrow(new IllegalStateException());
  }

  void five() {
    Service b = mock(Service.class);
    doReturn(1).when(b).count(); // BAD
  }
}
