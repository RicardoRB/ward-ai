using System;

public class Compares
{
    public bool Check(string a, string b)
    {
        var x = string.Equals(a, b);
        var y = string.Compare(a, b) < 0;
        var z = string.Compare(a, b) == 1;
        var w = string.Compare(a, 0, b, 1, 3, StringComparison.Ordinal) == 0;
        return x || y || z || w;
    }

    // var x = string.Compare(a, b) == 0;
    private string text = "var x = string.Compare(a, b) == 0;";
}
