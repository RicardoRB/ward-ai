using System.Diagnostics.CodeAnalysis;
public class A
{
    [SuppressMessage("Category", "CA1000")]
    public void M() { }
    [System.Diagnostics.CodeAnalysis.SuppressMessage("Category", "CA1001:Id", Scope = "member")]
    public void N() { }
    [SuppressMessageAttribute("C", "ID")]
    public void P() { }
}
