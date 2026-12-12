using System;
using System.Collections.Generic;
public class A
{
    private (int, int) a;
    private Tuple<int, int> b;
    public void M()
    {
        var c = ValueTuple.Create(1, 2);
        // ValueTuple<int, int> d;
        var e = "ValueTuple<int, int>";
        var f = new List<(int, int)>();
    }
}
