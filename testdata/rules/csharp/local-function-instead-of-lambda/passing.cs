using System;
using System.Linq.Expressions;

public class Maths
{
    public int Run()
    {
        int twice(int x) => x * 2;
        Func<int, int> reassigned = x => x * 2;
        reassigned = x => x * 3;
        Func<int, int> counted = x => x;
        counted += y => y;
        Expression<Func<int, int>> tree = x => x * 2;
        Func<int> plain = Value;
        return twice(1) + reassigned(1) + counted(1) + plain();
    }

    private int Value() => 1;
}
