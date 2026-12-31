package demo;

import java.lang.ref.Reference;

final class Fences {
  void use(Object owner) {
    Reference.reachabilityFence(owner);
  }
}

class Loose {
  void use(Object owner) {
    try {
      java.lang.ref.Reference.reachabilityFence(owner);
    } finally {
    }
  }
}
