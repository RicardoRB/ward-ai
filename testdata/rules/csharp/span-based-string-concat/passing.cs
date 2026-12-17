using System;

public class Names
{
    public string Join(string first, string second, int count)
    {
        var a = string.Concat(first.AsSpan(1), second);
        var b = first.Substring(1);
        var c = first + second;
        var d = first + "-" + second + "-" + first.Substring(1);
        var e = string.Concat(first, second.Substring(1), count);
        return a + b + c + d + e;
    }
}
