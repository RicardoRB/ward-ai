using System;

class Names
{
    string Rest(string text, int start, int length, ReadOnlySpan<char> chars, int[] numbers)
    {
        var a = text[1..];
        var b = text[start..(start + length)];
        var c = text.IndexOf('x');
        var d = text.Substring();
        var e = numbers.Slice(1);
        var f = new Source().Substring(2);
        return a + b + c + d + e + f + chars.Length;
    }
}

class Source
{
    public string Substring(int from) => "";
}

static class Extra
{
    public static int[] Slice(this int[] values, int from) => values;
}
