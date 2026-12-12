import java.util.concurrent.Callable;

class Callbacks {
  Callable<Void> task() {
    return () -> null;
  }

  void run(java.util.Optional<Void> none) {
    Object value = null;
  }
}

final class QuotedVoid {
  // Void nothing = null;
  private String quoted = "Void nothing = null;";
}
