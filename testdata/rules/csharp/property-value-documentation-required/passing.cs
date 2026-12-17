public class Box
{
    /// <summary>Gets the width.</summary>
    /// <value>The width in pixels.</value>
    public int Width { get; }

    /// <inheritdoc/>
    public int Depth { get; }

    /// <summary>Counts the boxes.</summary>
    public int Count() { return 1; }

    /// <summary>The label.</summary>
    public string label;

    public int Undocumented { get; }

    // <summary>Gets the weight.</summary>
    public int Weight { get; }

    private string text = "/// <summary>Gets the weight.</summary>";
}
