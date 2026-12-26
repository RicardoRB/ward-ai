public class Box
{
    private const string Text = "/// <summary>Gets the weight.</summary>";
    /// <summary>Gets the width.</summary>
    /// <value>The width in pixels.</value>
    public int Width { get; }

    /// <inheritdoc/>
    public int Depth { get; }

    /// <summary>Counts the boxes.</summary>
    /// <returns>The count.</returns>
    public int Count() { return 1; }

    /// <summary>The label.</summary>
    public string label;

    public int Undocumented { get; }

    // <summary>Gets the weight.</summary>
    public int Weight { get; }

}
