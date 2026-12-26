public class A
{
    private const string Text = "/// <summary>Gets or sets x.</summary> public int Fake { get; private set; }";
    /// <summary>Gets the name.</summary>
    public string Name { get; private set; }

    /// <summary>Gets or sets the size.</summary>
    public int Size { get; set; }

    /// <summary>Gets or sets the weight.</summary>
    public int Weight { get; protected set; }

    // <summary>Gets or sets the mode.</summary>
    public int Ordinary { get; private set; }
}
