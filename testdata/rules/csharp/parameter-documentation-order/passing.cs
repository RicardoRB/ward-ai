public class A
{
    /// <summary>Adds.</summary>
    /// <param name="a">First.</param>
    /// <param name="b">Second.</param>
    public int Add(int a, int b) { return a + b; }

    /// <summary>Only the second.</summary>
    /// <param name="b">Second.</param>
    public int Part(int a, int b) { return b; }

    /// <summary>None.</summary>
    public void Nothing(int a) { }

    // <param name="zzz">Not documentation.</param>
    public void Ordinary(int a) { }
    private string text = "/// <param name=\"zzz\">x</param>";
}

public class VerbatimOrderWards
{
    /// <summary>Raises.</summary>
    /// <param name="event">The event name.</param>
    /// <param name="count">How many times.</param>
    public void Raise(string @event, int count) { }
}
