using System;
public class A
{
    public void M()
    {
        Action a = delegate { };
        Action<int> b = delegate(int x) { };
        Action c = () => { };
        // Action d = delegate() { };
        var e = "delegate() { }";
    }
}
