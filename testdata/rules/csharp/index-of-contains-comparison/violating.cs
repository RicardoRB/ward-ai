public class Finds
{
    public bool Check(string text, string part)
    {
        var a = text.IndexOf(part) >= 0;
        var b = text.IndexOf(part) != -1;
        var c = text.IndexOf(part) < 0;
        var d = text.IndexOf(part) > -1;
        return text.IndexOf(part) == -1 || a || b || c || d;
    }
}
