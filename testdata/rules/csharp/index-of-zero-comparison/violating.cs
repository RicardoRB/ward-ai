public class Prefixes
{
    public bool Check(string text, string prefix)
    {
        var a = text.IndexOf(prefix) == 0;
        return text.IndexOf("x") != 0 || a;
    }
}
