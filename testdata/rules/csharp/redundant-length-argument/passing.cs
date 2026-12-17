public class Texts
{
    public string Tail(string text, int start, int other)
    {
        var a = text.Substring(start);
        var b = text.Substring(start, text.Length - other);
        var c = text.Substring(start, 3);
        return a + b + c;
    }

    // text.Substring(start, text.Length - start);
    private string note = "text.Substring(start, text.Length - start);";
}
