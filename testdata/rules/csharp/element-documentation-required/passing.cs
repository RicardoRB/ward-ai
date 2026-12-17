using System;
/// <summary>A documented type.</summary>
public class Widget
{
    /// <summary>The count.</summary>
    public int Count;

    /// <summary>Runs.</summary>
    [Obsolete]
    public void Run() { }

    private int hidden;
    int implicitHidden;
    private void Quiet() { }

    /// <inheritdoc/>
    public override string ToString() => "";

    /** <summary>Block style.</summary> */
    public int Other;

    private class Nested { public int Deep; public void Go() { } }

    public partial class Part { }

    void IDisposable.Dispose() { }

    // public int Commented;
    private string text = "/// <summary>x</summary> public int Fake;";
}
