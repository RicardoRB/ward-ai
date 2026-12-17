public class A
{
    /// <summary>Counts.</summary>
    /// <returns>The count.</returns>
    public int Count() { return 1; }

    /// <summary>Links.</summary>
    /// <returns><see cref="A"/></returns>
    public A Link() { return this; }

    // <returns></returns>
    public int Ordinary() { return 1; }
    private string text = "/// <returns></returns>";
}
