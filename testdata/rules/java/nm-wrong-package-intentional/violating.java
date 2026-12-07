import java.awt.Event; class Child extends Base {
  void handle(Event e) {
  }
  void handle(Holder.Event e) {
  }
}

class Base {
  void handle(Holder.Event e) {}
}
class Holder {
  class Event {}
}
