using System;

public class Compares
{
    public bool Check(string a, string b)
    {
        var x = string.Compare(a, b) == 0;
        var y = String.Compare(a, b, StringComparison.Ordinal) != 0;
        return x || y;
    }
}
