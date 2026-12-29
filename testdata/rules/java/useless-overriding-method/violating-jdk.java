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

final class Words extends ArrayList<String> {
  @Override
  public boolean add(String word) {
    return super.add(word);
  }
}

class Sink<T> {
  public void accept(T value) {}
}

final class TextSink extends Sink<String> {
  @Override
  public void accept(String value) {
    super.accept(value);
  }
}
