public class Totals
{
    public int Run(int a, int b, string s, string t)
    {
        a += b;
        a = b + a;
        a = a + b + 1;
        s = t + "x";
        t ??= s;
        return a + b;
    }

    // a = a + b;
    private string text = "a = a + b;";
}
