public class A : System.IDisposable
{
    private int field;
    public void M() { }
    static A() { }
    ~A() { }
    void System.IDisposable.Dispose() { }
    partial void OnChanged();
    // int hidden;
    private string text = "int hidden;";
}
internal interface I
{
    void M();
    int P { get; }
}
