package sample;

class Sample {
  void run(Other other) {
    other.get().use();
  }
}

class Other {
  Result get() { return null; }
  String getName() { return ""; }
  Other with() { return this; }
  void use() {}
  java.util.Optional<String> find() { return null; }
}
class Result {
  void use() {}
}
record Point(int x) {
  Result scale() { return null; }
}

class Basket implements Iterable<Result> {
  public java.util.Iterator<Result> iterator() { return null; }
  void mark() {}
}
class Shelf {
  private Shelf next;
  private Item kept;
  Result held() { return next.held(); }
  Basket pick() { return null; }
}
class Builder {
  Result lookup() { return null; }
}
class Owners {
  private java.util.List<Item> items;

  void reach(Shelf shelf, Builder builder, java.util.List<Item> others) {
    shelf.held().use();
    shelf.pick().mark();
    builder.lookup().use();
    for (Item item : others) {
      item.part().use();
    }
    others.forEach(each -> each.part().use());
    Item first = others.get(0);
    first.part().use();
  }
}
class Item {
  private Item next;
  Result part() { return next.part(); }
}
class Page {
  private Page next;
  Result part() { return next.part(); }
  Page found() { return next.found(); }
  static Page parse(String text) { return new Page(); }
}
class Reading {
  private Page held;

  void notMade(Page given) {
    given.part().use();
    held.part().use();
    Page created = new Page();
    Page other = given.found();
    other.part().use();
    created = given;
    created.part().use();
    Runnable later = () -> {
      Page local = given.found();
      local.part().use();
    };
    Page parsed = Page.parse("a");
    java.util.function.Consumer<Page> each = page -> page.part().use();
  }
}
