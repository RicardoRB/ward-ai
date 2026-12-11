package demo;

import java.lang.ref.Reference;

final class Fences {
  void use(Object owner) {
    Reference.reachabilityFence(owner);
  }
}
