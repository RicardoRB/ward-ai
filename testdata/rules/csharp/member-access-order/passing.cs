public class A
{
    private const string Text = "private int x; public int y;";
    public int Visible;
    internal int Inner;
    protected internal int Both;
    protected int Shared;
    private int hidden;

    public A(int a) { }
    private A() { }

    public void Loud() { }
    private void Quiet() { }

    // private int a;
    // public int b;
}
