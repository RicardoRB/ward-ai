namespace N
{
    public delegate int Handler<T>(T value, params object[] rest);
    public enum Color { Red, Green }
    public static class Util { public static void Run() {} static Util() {} }
    public abstract class Base<T> : System.IDisposable where T : class, new()
    {
        public const string Name = "n";
        public readonly int Count, Size;
        protected internal virtual void Hook(ref int a, out string b, in long c, int d = 1) { b = ""; }
        private protected void Hidden() {}
        internal void Inside() {}
        public abstract T Make<U>(U seed) where U : struct;
        public int this[int i] { get => i; private set {} }
        public string Label { get; init; }
        public event System.EventHandler Changed;
        public event System.EventHandler Custom { add {} remove {} }
        public static Base<T> operator +(Base<T> a, Base<T> b) => a;
        public static implicit operator string(Base<T> b) => "";
        void System.IDisposable.Dispose() {}
        public sealed override string ToString() => "";
        public void Shapes(System.Collections.Generic.List<int>[] a, (int _x, T y) t, int[] last) {}
        public class Inner<V> { public T Outer; public V Own; }
    }
    public record Point(int X, int Y);
    public record struct Pair(string A);
    public struct Cell { public void Touch() {} }
    public interface IShape { double Area { get; } void Draw() {} static int Count() => 0; }
}
