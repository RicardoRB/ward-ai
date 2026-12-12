using System.Diagnostics;
public class A
{
    public void M(int x)
    {
        Debug.Assert(x > 0, "x must be positive");
        Debug.Fail("unreachable");
        Trace.Assert(x > 0);
        // Debug.Assert(x > 0);
        var text = "Debug.Assert(x > 0);";
    }
}
