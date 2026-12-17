public class Names
{
    public bool Check(string a, string b)
    {
        var x = a.ToLower() == b;
        var y = a == b.ToUpperInvariant();
        return a.ToLowerInvariant().Equals(b) || a.ToUpper().StartsWith(b) || x || y;
    }
}
