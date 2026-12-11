public class A
{
    /// <summary>Gets the name.</summary>
    public string Name { get; private set; }

    /// <summary>Gets or sets the size.</summary>
    public int Size { get; set; }

    /// <summary>Gets or sets the weight.</summary>
    public int Weight { get; protected set; }

    // <summary>Gets or sets the mode.</summary>
    public int Ordinary { get; private set; }
    private string text = "/// <summary>Gets or sets x.</summary> public int Fake { get; private set; }";
}

public class GetOnlyWards
{
    /// <summary>Gets or sets the queue name.</summary>
    public string Queue { get; }
}
