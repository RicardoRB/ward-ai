using System;

public class Names
{
    public bool Same(string a, string b) => a.Equals(b);

    public bool Static(string a, string b) => string.Equals(a, b);

    public int Order(string a, string b) => string.Compare(a, b);

    public bool Starts(string a) => a.StartsWith("x");

    public bool Ends(string a, string suffix) => a.EndsWith(suffix);

    public int Find(string a, string b) => a.IndexOf(b);

    public int FindFrom(string a, string b, int start) => a.LastIndexOf(b, start);

    public bool Has(string a, string b) => a.Contains(b);

    public string Swap(string a) => a.Replace("x", "y");

    public bool Invariant(string a, string b) => string.Equals(a, b, StringComparison.InvariantCulture);

    public bool InvariantIgnoreCase(string a, string b) => a.Equals(b, StringComparison.InvariantCultureIgnoreCase);

    public int InvariantOrder(string a, string b) => string.Compare(a, b, StringComparison.InvariantCulture);
}
