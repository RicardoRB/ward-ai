public class A
{
    private const int K = 1;
    private int field;
    private string text = "public void Late() { }";
    public A() { }
    ~A() { }
    public delegate void D();
    public event System.EventHandler E;
    public enum En { One }
    public interface I { }
    public int P { get; set; }
    public int this[int i] => i;
    public static implicit operator int(A a) => 0;
    public static A operator +(A a, A b) => a;
    public void M() { }
    public struct S { }
    public class C { }
    public record R(int X);
    // public void Late() { }
}
