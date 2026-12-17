using System.Collections.Generic;

public class Both : System.Collections.IEnumerable, IEnumerable<int>
{
    public IEnumerator<int> GetEnumerator() => null;
    System.Collections.IEnumerator System.Collections.IEnumerable.GetEnumerator() => null;
}

public class OnlyGeneric : IEnumerable<string>
{
    public IEnumerator<string> GetEnumerator() => null;
    System.Collections.IEnumerator System.Collections.IEnumerable.GetEnumerator() => null;
}

public class Table : System.Collections.IDictionary
{
}

internal class Hidden : System.Collections.IEnumerable
{
    public System.Collections.IEnumerator GetEnumerator() => null;
}

public class Plain { }

public class Child : Both { }
