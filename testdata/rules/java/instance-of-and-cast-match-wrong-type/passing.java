import java.util.ArrayList;

class CastWrongTypePassing {
  CharSequence widening(Object o) {
    if (o instanceof String) {
      return (CharSequence) o;
    }
    return null;
  }

  Integer narrowing(Object o) {
    if (o instanceof Number) {
      return (Integer) o;
    }
    return null;
  }

  Runnable interfaceCast(Object o) {
    if (o instanceof ArrayList) {
      return (Runnable) o;
    }
    return null;
  }

  Integer otherOperand(Object o, Object p) {
    if (o instanceof String) {
      return (Integer) p;
    }
    return null;
  }

  Integer reassigned(Object o, Object next) {
    if (o instanceof String) {
      o = next;
      return (Integer) o;
    }
    return null;
  }

  Integer outside(Object o) {
    if (o instanceof String) {
      return null;
    }
    return (Integer) o;
  }
}
