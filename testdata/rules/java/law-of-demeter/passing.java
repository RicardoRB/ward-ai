package sample;

import java.util.List;

class Sample {
  private Order order;
  private List<Order> orders;
  private Sample next;

  void near(Order given) {
    order.getCustomer().getName();
    order.getCustomer().change();
    given.getCustomer().change();
    order.getCustomer().getAddress();
    given.customer.change();
    this.order.getCustomer().change();
    own().getCustomer().change();
    new Order().getCustomer().change();
    Order.parse("a").getCustomer().change();
    order.clone().getCustomer().change();
    Kind.FIRST.getOwner().change();
  }

  Order own() { return order; }
  Order getOrder() { return order; }

  Address returned(Order given) {
    return given.getCustomer().getAddress();
  }

  void passedOnly(Order given) {
    use(given.getCustomer().getAddress());
    Address address = given.getCustomer().getAddress();
    use(address);
    boolean same = address == null;
    System.out.println(given.getCustomer().getAddress());
    String text = "" + given.getCustomer().getAddress();
    Address[] kept = {address};
  }

  void use(Object value) {}

  void libraryTypes(Order given, com.example.unknown.Session session) {
    given.getCustomer().getName().trim();
    given.getCustomer().getNames().size();
    given.getCustomer().getNames().get(0).length();
    session.getUser().getAddress().print();
    session.getUser().getAddress().getStreet().getName().trim();
    Thread.currentThread().getContextClassLoader().getParent().getClass();
    given.getCustomer().getClass().getSimpleName().trim();
    orders.stream().map(Order::getCustomer).count();
  }

  void builders() {
    new Builder().named("a").sized(1).build().print();
    Builder.of().named("a").sized(1).build().print();
  }

  void ownClass(Sample other) {
    other.next.next.near(order);
    next.next.order.toString();
    other.getOrder().getCustomer();
    Sample second = next.next;
    second.order.toString();
  }

  void values(Pair pair, Kind kind) {
    pair.left().right().change();
    kind.getOwner().change();
  }

  void walk(Node first) {
    for (Node node = first; node != null; node = node.getNext()) {
      node.print();
    }
  }

  void notReaching(Order given, Address near) {
    Address address = given.getCustomer().getAddress();
    address = near;
    address.print();
  }
}

enum Kind {
  FIRST;

  Customer getOwner() { return null; }
}

record Pair(Pair left, Customer right) {}

class Builder {
  static Builder of() { return new Builder(); }
  Builder named(String name) { return this; }
  Builder sized(int size) { return this; }
  Address build() { return null; }
}

class Order {
  Customer customer;
  Customer getCustomer() { return customer; }
  static Order parse(String text) { return new Order(); }
  public Order clone() { return new Order(); }
}

class Customer {
  Address address;
  Address getAddress() { return address; }
  String getName() { return ""; }
  List<String> getNames() { return null; }
  void change() {}
}

class Address {
  void print() {}
}

class Node {
  Node getNext() { return this; }
  void print() {}
}
