public class A
{
    public int M(int a, int b, int c)
    {
        var w = a + (b * c);
        var u = (a * b) - c;
        var s = a + b - c;
        var t = a * b / c;
        var v = a & b & c;
        var x = (a & b) | c;
        // var y = a + b * c;
        var z = "a + b * c";
        return w;
    }
}
