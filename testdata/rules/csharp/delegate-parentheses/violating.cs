using System;
public class A
{
    public void M()
    {
        Action a = delegate() { };
        Func<int> f = delegate() { return 1; };
    }
}
