public class Reversed
{
    public bool Check(string text)
    {
        var a = 0 <= text.IndexOf("a");
        var b = 0 > text.IndexOf('b');
        var c = -1 < text.IndexOf("c");
        var d = -1 != text.IndexOf("d");
        var e = -1 == text.IndexOf("e");
        return a || b || c || d || e;
    }
}
