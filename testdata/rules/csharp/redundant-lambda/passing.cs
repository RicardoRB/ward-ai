using System;
using System.Linq;

public class Mapping
{
    public void Run(int[] items)
    {
        var a = items.Select(Convert);
        var b = items.Select(x => Convert(x + 1));
        var c = items.Select(x => Convert(x, 2));
        var d = items.Select(x => x.ToString());
        var e = items.Select(x => x.Equals(x));
        Func<int, int> e2 = x => Convert(1);
    }

    private int Convert(int x) => x;

    private int Convert(int x, int y) => x;

    // var a = items.Select(x => Convert(x));
    private string text = "var a = items.Select(x => Convert(x));";
}
