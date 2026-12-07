final class Check {
  String test(int[] values) {
    return String.format("%s", java.util.Arrays.toString(values));
  }

  Object several(java.lang.reflect.Method method, Object target, byte[] data) throws Exception {
    return method.invoke(target, 1, data);
  }

  Object handle(java.lang.invoke.MethodHandle handle, byte[] data) throws Throwable {
    return handle.invoke(data);
  }
}
