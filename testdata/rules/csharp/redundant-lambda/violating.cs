using System;
using System.Linq;

public class Mapping
{
    public void Run(int[] items)
    {
        var a = items.Select(x => Convert(x));
        Func<string, int> parse = s => Parse(s);
    }

    private int Convert(int x) => x;

    private int Parse(string s) => 1;
}
