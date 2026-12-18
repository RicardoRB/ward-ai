import java.util.ArrayList;

class NestedInstanceOfPassing {
  void narrowing(Object o) {
    if (o instanceof Number) {
      if (o instanceof Integer) {
        System.out.println("a number that is an integer");
      }
    }
  }

  void interfaceAndClass(Object o) {
    if (o instanceof ArrayList) {
      if (o instanceof Runnable) {
        System.out.println("a subclass could be both");
      }
    }
  }

  void otherOperand(Object o, Object p) {
    if (o instanceof String) {
      if (p instanceof Integer) {
        System.out.println("different values");
      }
    }
  }

  void reassigned(Object o, Object next) {
    if (o instanceof String) {
      o = next;
      if (o instanceof Integer) {
        System.out.println("o changed");
      }
    }
  }

  void elseBranch(Object o) {
    if (o instanceof String) {
      System.out.println("string");
    } else if (o instanceof Integer) {
      System.out.println("integer");
    }
  }
}
