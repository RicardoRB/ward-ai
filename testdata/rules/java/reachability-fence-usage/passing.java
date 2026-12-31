package demo;

final class Fences {
  // Reference.reachabilityFence(owner) keeps an object alive
  static final String TEXT = "Reference.reachabilityFence(owner)";

  void use(Object owner) {
    owner.hashCode();
  }
}

class Held {
  void use(Object owner) {
    try {
    } finally {
      java.lang.ref.Reference.reachabilityFence(owner);
    }
  }
}
