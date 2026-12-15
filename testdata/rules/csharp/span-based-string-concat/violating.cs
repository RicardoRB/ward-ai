public class Names
{
    public string Join(string first, string second)
    {
        var a = string.Concat(first.Substring(1), second);
        var b = first.Substring(2) + second;
        var c = first + "-" + second.Substring(0, 3);
        return a + b + c;
    }
}
