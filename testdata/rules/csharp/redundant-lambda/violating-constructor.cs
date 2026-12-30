using System;
using System.Collections.Generic;

public class Rule<TIn, TOut>
{
    public Rule(string name, Func<TIn, TOut> read)
    {
    }
}

public class Check<T> : Rule<T, bool>
{
    public Check(Func<T, bool> test) : base("check", x => test(x))
    {
    }

    public Check(Func<T, bool> test, string name) : this(x => test(x))
    {
    }
}

public class Total
{
    public Total(Func<int, int> apply)
    {
    }
}

public class Builder
{
    public object Build<T, TProperty>(Func<T, TProperty> func)
    {
        return new Rule<T, TProperty>("name", x => func(x));
    }

    public object Lengths(Dictionary<string, Func<string, int>> cache)
    {
        var compiled = Pick(cache);
        return new Rule<string, int>("length", x => compiled(x));
    }

    public object Totals(Func<int, int> twice)
    {
        var a = new Total(x => twice(x));
        var b = new Total(x => Doubled(x));
        var c = new Step(x => twice(x));
        var d = new Step(x => Doubled(x));
        return new object[] { a, b, c, d };
    }

    private Func<string, int> Pick(Dictionary<string, Func<string, int>> cache) => cache["length"];

    private int Doubled(int x) => x * 2;
}
