import com.google.errorprone.annotations.DoNotCall;

class Unsupported {
  @DoNotCall
  public void add(String item) {
    throw new UnsupportedOperationException();
  }

  @Override
  public void remove(String item) {
    throw new UnsupportedOperationException();
  }

  private void hidden() {
    throw new IllegalStateException();
  }

  void logs(String item) {
    System.out.println(item);
    throw new IllegalStateException();
  }
}

abstract class Base {
  abstract void run();
}
