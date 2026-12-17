using System;
using System.Globalization;

public class Names
{
    public bool Same(string a, string b) => a.Equals(b, StringComparison.Ordinal);

    public bool Static(string a, string b) => string.Equals(a, b, StringComparison.OrdinalIgnoreCase);

    public int Order(string a, string b) => string.Compare(a, b, StringComparison.CurrentCulture);

    public int OrderIgnoreCase(string a, string b) => string.Compare(a, b, StringComparison.CurrentCultureIgnoreCase);

    public bool Starts(string a) => a.StartsWith("x", StringComparison.Ordinal);

    public int Find(string a, string b) => a.IndexOf(b, StringComparison.Ordinal);

    public bool Has(string a, string b) => a.Contains(b, StringComparison.OrdinalIgnoreCase);

    public string Swap(string a) => a.Replace("x", "y", StringComparison.Ordinal);

    public bool Operator(string a, string b) => a == b;

    // Overloads that have no comparison counterpart, and other types.
    public bool Character(string a) => a.Contains('x') && a.StartsWith('y') && a.EndsWith('z');

    public int FindCharacter(string a) => a.IndexOf('x');

    public string SwapCharacter(string a) => a.Replace('x', 'y');

    public int Culture(string a, string b) => string.Compare(a, b, true, CultureInfo.InvariantCulture);

    public bool Boxed(object a, object b) => a.Equals(b);

    public bool Own(Version a, Version b) => a.Equals(b);

    public bool Ids(Guid a, Guid b) => a.Equals(b);

    public bool Equal(Item a, Item b) => a.Equals(b);

    public int Compared(Item a, Item b) => a.CompareTo(b);

    public bool Mine(Item a, string b) => a.StartsWith(b);

    // A comparison that is invariant by name but is not an argument of an equality call.
    public int Search(string a, string b) => a.IndexOf(b, StringComparison.InvariantCulture);
}

public class Item : IComparable<Item>
{
    public int CompareTo(Item other) => 0;

    public bool StartsWith(string prefix) => true;
}
