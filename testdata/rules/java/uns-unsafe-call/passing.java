import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;
import sun.misc.Signal;
import com.example.misc.Unsafe;

class Passing {
  private static final VarHandle COUNT;

  static {
    try {
      COUNT = MethodHandles.lookup().findVarHandle(Passing.class, "count", int.class);
    } catch (ReflectiveOperationException e) {
      throw new ExceptionInInitializerError(e);
    }
  }

  volatile int count;
}
