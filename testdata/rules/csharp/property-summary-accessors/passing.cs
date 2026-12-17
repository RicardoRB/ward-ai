public class A
{
    /// <summary>Gets or sets the name.</summary>
    public string Name { get; set; }

    /// <summary>Gets the size.</summary>
    public int Size { get; }

    /// <summary>Gets the area.</summary>
    public int Area => 1;

    /// <summary>Gets or initializes the id.</summary>
    public int Id { get; init; }

    /// <summary>Gets the weight.</summary>
    public int Weight { get; private set; }

    /// <summary>Sets the mode.</summary>
    public int Mode { set { } }

    /// <summary>Gets or sets the label; the setter is private.</summary>
    public string Label { get; private set; }

    /// <summary>Method, not a property.</summary>
    public int this[int i] => i;

    // <summary>The name.</summary>
    public int Ordinary { get; set; }
    private string text = "/// <summary>The name.</summary> public int Fake { get; }";
}
