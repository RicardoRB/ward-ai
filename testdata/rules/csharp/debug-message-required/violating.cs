using System.Diagnostics;
public class A
{
    public void M(int x)
    {
        Debug.Assert(x > 0);
        Debug.Assert(x > 0, "");
        Debug.Fail("");
        Debug.Fail("  ");
    }
}
