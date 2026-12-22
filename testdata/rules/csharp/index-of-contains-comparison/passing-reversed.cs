using System.Collections.Generic;

public class Reversed
{
    public bool Check(string text, List<string> list, string? maybe)
    {
        var a = 0 < text.IndexOf("a");
        var b = 0 >= text.IndexOf("b");
        var c = 1 <= text.IndexOf("c");
        var d = -1 > text.IndexOf("d");
        var e = 0 <= list.IndexOf("e");
        var f = -1 != maybe?.IndexOf("f");
        var g = 0 <= text.IndexOf("g", System.StringComparison.Ordinal);
        return a || b || c || d || e || f || g;
    }
}
