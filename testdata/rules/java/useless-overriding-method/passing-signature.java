import java.lang.annotation.ElementType;
import java.lang.annotation.Target;
import java.util.ArrayList;
import java.util.List;

@Target({ElementType.TYPE_PARAMETER, ElementType.TYPE_USE, ElementType.METHOD, ElementType.PARAMETER})
@interface Audited {}

class Item {}

class Parcel extends Item {}

// The inherited method is generic, the override is not.
class Shelf<T> {
  public <X> X[] copyInto(X[] target) {
    return target;
  }

  public <U extends T> U newest(Class<U> kind) {
    return null;
  }

  public T keep(T item) {
    return item;
  }
}

class ItemShelf<T extends Item> extends Shelf<T> {
  @Override
  public T[] copyInto(T[] target) {
    return super.copyInto(target);
  }

  @Override
  public <U extends T> U newest(Class<U> kind) {
    return super.newest(kind);
  }

  @Override
  public T keep(T item) {
    return super.keep(item);
  }
}

class LabelShelf extends Shelf<String> {
  @Override
  public String keep(String item) {
    return super.keep(item);
  }
}

class Finder {
  public <R extends Item> R find() {
    return null;
  }
}

class ParcelFinder extends Finder {
  @Override
  public Parcel find() {
    return super.find();
  }
}

class Basket<T extends Item> extends ArrayList<T> {
  @Override
  public T[] toArray(T[] target) {
    return super.toArray(target);
  }
}

class Words extends ArrayList<String> {
  @Override
  public boolean add(String word) {
    return super.add(word);
  }
}

class Sink<T> {
  public void accept(T value) {}
}

class TextSink extends Sink<String> {
  @Override
  public void accept(String value) {
    super.accept(value);
  }
}

class Mailer {
  public void send(String[] recipients) {}

  public void cc(String... recipients) {}
}

class ListMailer extends Mailer {
  @Override
  public void send(String... recipients) {
    super.send(recipients);
  }

  @Override
  public void cc(String[] recipients) {
    super.cc(recipients);
  }
}

class Catalog {
  public List names() {
    return new ArrayList<>();
  }

  public void addAll(List<String> names) {}
}

class TypedCatalog extends Catalog {
  @Override
  public List<String> names() {
    return super.names();
  }

  @Override
  public void addAll(List names) {
    super.addAll(names);
  }
}

class Depot {
  public Item next() {
    return new Item();
  }

  void open() {}

  public void lock() {}

  public void seal() {}

  public void audit(String note) {}

  public String owner() {
    return "";
  }

  public <T> T unwrap(Object value) {
    return null;
  }
}

class ParcelDepot extends Depot {
  @Override
  public Parcel next() {
    return (Parcel) super.next();
  }

  @Override
  public void open() {
    super.open();
  }

  @Override
  public synchronized void lock() {
    super.lock();
  }

  @Override
  public final void seal() {
    super.seal();
  }

  @Override
  public void audit(@Audited String note) {
    super.audit(note);
  }

  @Override
  public @Audited String owner() {
    return super.owner();
  }

  @Override
  public <@Audited T> T unwrap(Object value) {
    return super.unwrap(value);
  }
}

class Archive extends Depot {
  @Audited
  @Override
  public void lock() {
    super.lock();
  }
}
