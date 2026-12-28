package sample;

import java.util.List;

class Report {
  private Order order;
  private Order[] orders;
  private List<Order> list;

  void chain() {
    order.getCustomer().getAddress().print();
  }

  void further(Order given) {
    given.getCustomer().getAddress().getStreet().print();
  }

  void fieldsOfOthers(Order given) {
    given.customer.address.print();
  }

  void local(Order given) {
    Address address = given.getCustomer().getAddress();
    address.print();
    address.print();
  }

  void branch(Order given, Address near, boolean far) {
    Address address = near;
    if (far) {
      address = given.getCustomer().getAddress();
    }
    address.print();
  }

  void conditional(Order given, Address near, boolean far) {
    (far ? given.getCustomer().getAddress() : near).print();
  }

  void cast(Order given) {
    Object found = given.getCustomer().getAddress();
    ((Address) found).print();
  }

  void loop(Order given) {
    for (Item item : given.getCustomer().getItems()) {
      item.print();
    }
  }

  void element(Order given) {
    given.getCustomer().getItems().get(0).print();
    orders[0].getCustomer().getAddress().print();
  }

  void lambdas() {
    list.forEach(each -> each.getCustomer().getAddress().print());
    list.stream().map(each -> each.getCustomer()).forEach(customer -> customer.getAddress().print());
  }

  void captured(Order given) {
    Address address = given.getCustomer().getAddress();
    Runnable later = () -> address.print();
  }

  void pattern(Order given) {
    Object found = given.getCustomer().getAddress();
    if (found instanceof Address address) {
      address.print();
    }
  }

  void switched(Order given, int kind, Address near) {
    Address address = switch (kind) {
      case 0 -> near;
      default -> given.getCustomer().getAddress();
    };
    address.print();
  }

  void walk(Node first) {
    Node node = first;
    while (node.hasMore()) {
      node = node.getNext();
      node.getOwner().print();
    }
  }
}

class Order {
  Customer customer;
  Customer getCustomer() { return customer; }
}

class Customer {
  Address address;
  Address getAddress() { return address; }
  List<Item> getItems() { return null; }
}

class Address {
  Street getStreet() { return null; }
  void print() {}
}

class Street {
  void print() {}
}

class Item {
  void print() {}
}

class Node {
  Node getNext() { return this; }
  Owner getOwner() { return null; }
  boolean hasMore() { return false; }
}

class Owner {
  void print() {}
}
