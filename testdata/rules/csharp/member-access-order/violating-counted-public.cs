public class A : IDisposable
{
    private A(int a) { }
    static A() { }
    private void Quiet() { }
    void IDisposable.Dispose() { }
}
