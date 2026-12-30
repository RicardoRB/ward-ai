import java.io.IOException;
import java.util.ArrayList;
import java.util.List;

class Item {}

class Fixed<T extends Item> {
  public T keep(T item) {
    return item;
  }
}

class FixedSub<T extends Item> extends Fixed<T> {
  @Override
  public T keep(T item) {
    return super.keep(item);
  }
}

class Register {
  public synchronized void reset(String name) {}

  public <A> A pick(A first) {
    return first;
  }

  public void send(String... recipients) {}

  public void load() throws IOException {}

  public void store() {}
}

class PlainRegister extends Register {
  @Override
  public void reset(String name) {
    super.reset(name);
  }

  @Override
  public <B> B pick(B first) {
    return super.pick(first);
  }

  @Override
  public void send(String... recipients) {
    super.send(recipients);
  }

  @Override
  public void load() throws IOException {
    super.load();
  }

  @Override
  public void store() throws IllegalStateException {
    super.store();
  }
}

class Names<T> {
  public List<T> all() {
    return new ArrayList<>();
  }
}

class Labels extends Names<String> {
  @Override
  public List<String> all() {
    return super.all();
  }
}

class Crate<E> extends ArrayList<E> {
  @Override
  public <X> X[] toArray(X[] target) {
    return super.toArray(target);
  }
}
