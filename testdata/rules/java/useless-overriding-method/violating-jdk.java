import java.util.ArrayList;

final class Names<E> extends ArrayList<E> {
  @Override
  public boolean add(E name) {
    return super.add(name);
  }

  @Override
  public String toString() {
    return super.toString();
  }
}

final class Worker extends Thread {
  public void interrupt() {
    super.interrupt();
  }
}
