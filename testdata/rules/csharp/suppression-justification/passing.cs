using System.Diagnostics.CodeAnalysis;
public class A
{
    [SuppressMessage("Category", "CA1000", Justification = "Part of the public contract.")]
    public void M() { }
    [System.Obsolete("use another")]
    public void N() { }
    // [SuppressMessage("Category", "CA1000")]
    private string text = "[SuppressMessage(\"Category\", \"CA1000\")]";
}
