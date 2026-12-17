public class A
{
    /// <summary>Has a period.</summary>
    public int One;

    /// <summary>
    /// Ends the sentence after a link to <see cref="A"/>.
    /// </summary>
    public int Two;

    /// <summary>Fine.</summary>
    /// <param name="a">The value.</param>
    /// <returns>The count.</returns>
    public int Count(int a) { return 1; }

    /// <summary><see cref="A"/></summary>
    public int OnlyLink;

    /// <summary></summary>
    public int Empty;

    // <summary>No period</summary>
    public int Ordinary;
    private string text = "/// <summary>No period</summary>";
}
