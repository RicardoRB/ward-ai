public class A
{
    public int M(int a, int b)
    {
        int x = a + b;
        var y = (a + b) * x;
        var t = (a, b);
        var z = (long)x;
        var f = (System.Func<int>)(() => 1);
        // int w = (a + b);
        var s = "(a + b)";
        if ((a + b) > 1) { return x; }
        return (a, b).Item1 + y + z;
    }
}
