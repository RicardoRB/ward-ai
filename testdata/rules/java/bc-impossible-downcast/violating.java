final class Check {
  Object test() {
    Object value = new Base();
    return (Child) value;
  }
}

class Base {}
class Child extends Base {}
