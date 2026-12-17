using System;

class Names
{
    string Rest(string text, int start, int length, ReadOnlySpan<char> chars, Span<byte> bytes)
    {
        var a = text.Substring(1);
        var b = text.Substring(start, length);
        var c = chars.Slice(start);
        var d = bytes.Slice(2, length);
        return a + b + c.ToString() + d.Length;
    }
}
