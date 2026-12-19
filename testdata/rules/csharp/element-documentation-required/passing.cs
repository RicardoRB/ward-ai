using System;
/// <summary>A documented type.</summary>
public class Widget
{
    private const string Text = "/// <summary>x</summary> public int Fake;";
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

    void IDisposable.Dispose() { }

    // public int Commented;
}
