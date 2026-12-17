import android.os.Binder;

class Service {
  void call() {
    long token = Binder.clearCallingIdentity();
    try {
      work();
    } finally {
      Binder.restoreCallingIdentity(token);
    }
  }

  void work() {}
}

final class QuotedIdentity {
  // Binder.restoreCallingIdentity(token);
  private String quoted = "Binder.restoreCallingIdentity(token);";
}
