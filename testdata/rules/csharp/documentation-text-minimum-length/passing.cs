public class Box
{
    private const string Text = "/// <summary>Width.</summary>";
    // <summary>Width.</summary>
    public int Ordinary;

    /// <summary>The width of the box.</summary>
    public int Width;

    /// <summary>The height of the box.</summary>
    /// <param name="a">The id.</param>
    public int Read(int a) { return a; }

}
