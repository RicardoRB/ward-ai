public class A : IDisposable, IList
{
    static A() { }
    public A(int a) { }
    void IDisposable.Dispose() { }
    public void Loud() { }
    private void Quiet() { }
    int IList.this[int i] => i;
    private int this[int i] => i;
}
