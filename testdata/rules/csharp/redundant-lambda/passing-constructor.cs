using System;

public delegate TOut Reader<in TIn, out TOut>(TIn value);

public class Own<TIn, TOut>
{
    public Own(Reader<TIn, TOut> read)
    {
    }
}

public class Two
{
    public Two(Func<int, int> apply)
    {
    }

    public Two(Func<int, long> widen)
    {
    }
}

public class Optional
{
    public Optional(Func<int, int> apply, bool cached = false)
    {
    }
}

public class Pair<TIn, TOut>
{
    public Pair(Func<TIn, TOut> read)
    {
    }
}

public class Builder
{
    public object Build<T, TProperty>(Func<T, TProperty> func, Func<object, object> loose)
    {
        var own = new Own<T, TProperty>(x => func(x));
        var swapped = new Pair<TProperty, T>(x => func(x));
        var other = new Pair<object, TProperty>(x => loose(x));
        return new object[] { own, swapped, other };
    }

    public object Totals(Func<int, int> twice)
    {
        var a = new Two(x => twice(x));
        var b = new Optional(x => twice(x));
        var c = new Choice(x => twice(x));
        var d = new Step(apply: x => twice(x));
        var e = new Outside.Widget(x => twice(x));
        return new object[] { a, b, c, d, e };
    }

    public object Reassigned(Func<int, int> twice)
    {
        var total = new Step(x => twice(x));
        twice = x => x;
        return total;
    }
}
