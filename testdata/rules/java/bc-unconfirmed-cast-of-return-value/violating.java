class Casts {
  String bad(java.util.function.Supplier<Object> supplier) {
    return (String) supplier.get();
  }
}

final class OtherArrays {
  static Object drop(Object array, int index) {
    return array;
  }

  static Object decode(int[] source) {
    return source;
  }

  long[] anotherArray(int[] values) {
    return (long[]) drop((Object) values, 0);
  }

  int[] notPassedOn(int[] values) {
    return (int[]) decode(values);
  }

  byte[] lookedUp(java.util.Map<Object, Object> known, byte[] key) {
    return (byte[]) known.get(key);
  }

  long[] anotherElement(Object values) {
    return (long[]) java.lang.reflect.Array.newInstance(Long.class, 2);
  }
}

class Copying {
  Object duplicate() {
    return new Copying();
  }

  java.sql.Timestamp narrower(java.util.Date start) {
    return (java.sql.Timestamp) start.clone();
  }
}

class CopyingMore extends Copying {
  CopyingMore another() {
    return (CopyingMore) super.duplicate();
  }

  @Override
  Object duplicate() {
    return (Unrelated) super.duplicate();
  }
}

class Unrelated extends CopyingMore {}

final class ReturnsOther {
  static <T extends CharSequence> T first(java.util.List<T> values, CharSequence unused) {
    return values.get(0);
  }

  static <T extends Appendable> T fill(T target) {
    return target;
  }

  String another(java.util.List<CharSequence> values, String unused) {
    return (String) first(values, (CharSequence) unused);
  }

  StringBuffer filled(StringBuilder target) {
    return (StringBuffer) fill((Appendable) target);
  }

  String read(java.io.ObjectInput input) throws Exception {
    return (String) input.readObject();
  }

  Class<?> owner(java.lang.reflect.ParameterizedType type) {
    return (Class<?>) type.getOwnerType();
  }
}
