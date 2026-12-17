using System;

public class Names
{
    public bool Check(string a, string b)
    {
        var x = a.Equals(b, StringComparison.OrdinalIgnoreCase);
        var y = a.ToLower();
        return x && y.Length > 0 && a == b;
    }

    // var x = a.ToLower() == b;
    private string text = "var x = a.ToLower() == b;";
}
