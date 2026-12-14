class Qualified {
  sun.misc.Unsafe field;

  Object get() throws Exception {
    return jdk.internal.misc.Unsafe.getUnsafe();
  }
}
