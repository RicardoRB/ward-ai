public class A
{
    public int M(int a, int b, int c)
    {
        var w = a + b * c;
        var u = a * b - c;
        var s = a << 2 + b;
        var t = a & b | c;
        var v = a + b & c;
        return w;
    }
}
