import android.os.Binder;

class Service {
  void call() {
    long token = Binder.clearCallingIdentity();
    work();
    Binder.restoreCallingIdentity(token);
  }

  void guarded() {
    long token = Binder.clearCallingIdentity();
    try {
      work();
    } catch (RuntimeException e) {
      Binder.restoreCallingIdentity(token);
    }
  }

  void work() {}
}
