public class A
{
    /// <summary>Text with &amp; entity, <see cref="A"/> and <c>code</c>.</summary>
    public int Fine;

    /// plain text without tags
    public int Plain;

    /// <summary>
    /// Multi-line summary.
    /// </summary>
    public int Lines;

    /** <summary>Block.</summary> */
    public int Block;

    // <summary>Not a documentation comment and not closed
    public int Ordinary;
    private string text = "/// <summary>unclosed";
}
