public class Totals
{
    public int Run(int a, int b, string s, string t)
    {
        a = a + b;
        a = a * 2;
        s = s + "x";
        t = t ?? s;
        b = b & 3;
        return a + b;
    }
}
