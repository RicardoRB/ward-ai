class CastsOk {
  String guarded(java.util.function.Supplier<Object> supplier) {
    if (supplier.get() instanceof String) {
      return (String) supplier.get();
    }
    return "";
  }

  String unknown(java.util.function.Supplier<String> supplier) {
    return (String) supplier.get();
  }

  String variable(Object value) {
    return (String) value;
  }
}

final class KeptArrays {
  static Object drop(Object array, int index) {
    return array;
  }

  static Object grow(Object array, Class<?> element) {
    return array;
  }

  long[] upcast(long[] values) {
    return (long[]) drop((Object) values, 0);
  }

  int[] plain(int[] values) {
    return (int[]) drop(values, 0);
  }

  <T> T[] generic(T[] values) {
    return (T[]) drop(values, 0);
  }

  long[] byField(Object values) {
    return (long[]) grow(values, Long.TYPE);
  }

  long[][] byLiteral() {
    return (long[][]) java.lang.reflect.Array.newInstance(long.class, 2, 2);
  }

  <T> T[] byClass(Class<T> element) {
    return (T[]) java.lang.reflect.Array.newInstance(element, 2);
  }
}

class Copied implements Cloneable {
  java.util.Date date(java.util.Date start) {
    return (java.util.Date) start.clone();
  }

  Copied fresh() throws CloneNotSupportedException {
    return (Copied) super.clone();
  }

  Object copy(int depth) {
    return new Copied();
  }
}

class CopiedMore extends Copied {
  @Override
  CopiedMore copy(int depth) {
    return (CopiedMore) super.copy(depth);
  }
}

final class Returned {
  static <T extends Appendable> T fill(int count, T target) {
    return target;
  }

  StringBuffer same(StringBuffer target) {
    return (StringBuffer) fill(1, (Appendable) target);
  }

  String read(java.io.ObjectInputStream input) throws Exception {
    return (String) input.readObject();
  }

  Class<?> raw(java.lang.reflect.ParameterizedType type) {
    return (Class<?>) type.getRawType();
  }

  String called(java.lang.reflect.Method method, Object target) throws Exception {
    return (String) method.invoke(target);
  }

  String stored(java.lang.reflect.Field field, Object target) throws Exception {
    return (String) field.get(target);
  }
}
