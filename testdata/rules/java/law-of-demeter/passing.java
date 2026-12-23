package sample;

class Sample {
  void run(Other other) {
    use(other.get());
    this.get().use();
  }
  void more(Other other, java.util.List<String> names, Point point) {
    other.getName().trim();
    other.with().use();
    names.stream().count();
    point.scale().use();
    other.find().isPresent();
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
class Remote {
  Result pull(final com.example.unknown.Session session) { return null; }
}
class Reader {
  void read(Remote remote) {
    remote.pull(null).use();
  }
}

class Basket extends java.util.ArrayList<Result> {
  void mark() {}
}
class Shelf {
  private Result kept;
  private Basket basket;
  Result kept() { return kept; }
  Result fresh() { return new Result(); }
  Basket basket() { return basket; }
  Basket pick() { return null; }
}
class Makers {
  static Result create() { return new Result(); }
}
class Builder {
  Result build() { return null; }
}
class Owners {
  private java.util.List<Item> items;

  void reach(Shelf shelf, Builder builder, Makers makers) {
    shelf.kept().use();
    shelf.fresh().use();
    shelf.pick().mark();
    makers.create().use();
    builder.build().use();
    for (Item item : items) {
      item.part().use();
    }
    items.forEach(each -> each.part().use());
    Item first = items.get(0);
    first.part().use();
  }
}
class Item {
  private Item next;
  Result part() { return next.part(); }
  void use() {}
}
class Page {
  private Page next;
  Result part() { return next.part(); }
  Tag tag() { return Tag.of(this); }
  static Page parse(String text) { return new Page(); }
}
class Tag {
  static Tag of(Page page) { return new Tag(); }
  void use() {}
}
class PageBuilder {
  Page build() { return null; }
}
class Reading {
  void made(PageBuilder builder, Page given) {
    Page created = new Page();
    created.part().use();
    Page parsed = Page.parse("a");
    parsed.part().use();
    parsed = new Page();
    Page built = builder.build();
    built.part().use();
    given.tag().use();
  }
}
