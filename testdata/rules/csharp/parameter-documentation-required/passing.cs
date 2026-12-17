public class A
{
    /// <summary>Adds.</summary>
    /// <param name="a">First.</param>
    /// <param name="b">Second.</param>
    public int Add(int a, int b) { return a + b; }

    /// <summary>No parameters.</summary>
    public void Run() { }

    /// <inheritdoc/>
    public void Other(int value) { }

    /// <include file="a.xml" path="doc/members/member"/>
    public void Included(int value) { }

    /// <summary>Out and ref.</summary>
    /// <param name="first">First.</param>
    /// <param name="second">Second.</param>
    public void Refs(ref int first, out int second) { second = 0; }

    // <summary>Not documentation.</summary>
    public void Ordinary(int value) { }
    private string text = "/// <summary>x</summary> public void Fake(int a) { }";
}

public class VerbatimWards
{
    /// <summary>Raises.</summary>
    /// <param name="event">The event name.</param>
    public void Raise(string @event) { }
}
