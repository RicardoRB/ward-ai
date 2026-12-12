public class Calc
{
    public int Twice(int a) => a * 2;

    public int Two(int a)
    {
        var b = a * 2;
        return b;
    }

    public void Nothing()
    {
        return;
    }

    public void Empty() { }

    public Calc()
    {
        Setup();
    }

    private void Setup() { }

    // public int Twice(int a) { return a * 2; }
    private string text = "public int Twice(int a) { return a * 2; }";
}
