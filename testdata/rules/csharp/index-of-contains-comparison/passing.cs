using System;
using System.Collections.Generic;

public class Finds
{
    public bool Check(string text, string part)
    {
        var a = text.Contains(part);
        var b = text.IndexOf(part) > 2;
        var c = text.IndexOf(part, 1) >= 0;
        var d = text.IndexOf(part) == 0;
        return a || b || c || d;
    }

    // var a = text.IndexOf(part) >= 0;
    private string note = "var a = text.IndexOf(part) >= 0;";
}

public class Receivers
{
    private readonly List<string> items = new();

    public bool Check(ReadOnlySpan<byte> buffer, int[] numbers, IList<string> list, Missing.Package.Parser parser)
    {
        List<string> calls = new();
        ReadOnlySpan<byte> line = buffer;
        return calls.IndexOf("open") >= 0
            || items.IndexOf("x") == -1
            || list.IndexOf("y") < 0
            || line.IndexOf("#"u8) >= 0
            || line.IndexOf(buffer) > -1
            || Array.IndexOf(numbers, 3) >= 0
            || parser.Text.IndexOf("a") >= 0
            || parser.Find("b").IndexOf("c") != -1;
    }
}
