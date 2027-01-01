using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using System.Linq.Expressions;

public delegate TResult Mapper<in TInput, out TResult>(TInput value);

public class Mapping
{
    private Func<int, int> swapped = x => x;

    public void Run(int[] items, Func<object, object> transform, IQueryable<int> query)
    {
        var a = items.Select(Convert);
        var b = items.Select(x => Convert(x + 1));
        var c = items.Select(x => Add(x, 2));
        var d = items.Select(x => x.ToString());
        var e = items.Select(x => x.Equals(x));
        Func<int, int> ignores = x => Convert(1);
        // Two delegate types do not convert to each other.
        Mapper<object, object> mapped = v => transform(v);
        // A delegate that is assigned again is read when the lambda runs.
        var f = items.Select(x => swapped(x));
        Func<int, int> step = y => y;
        var g = items.Select(x => step(x));
        step = y => y + 1;
        // Method groups that need a conversion, or do not exist as one.
        Func<int, long> widened = x => Convert(x);
        Func<int, object> boxed = x => Convert(x);
        Action<int> discarded = x => Convert(x);
        Func<int, int> overloaded = x => Twice(x);
        Func<int, int> several = x => Sum(x);
        Func<int, int> defaulted = x => Scale(x);
        Func<int, int> generic = x => Identity(x);
        Action<string> traced = s => Trace(s);
        Expression<Func<int, int>> tree = x => Convert(x);
        var h = query.Select(x => Convert(x));
        var i = items.Select(x => Missing(x));
    }

    public void Shadow(int[] items)
    {
        // The local function hides the method, and is not one this rule reads.
        var a = items.Select(x => Convert(x));
        long Convert(int x) => x;
    }

    private int Convert(int x) => x;

    private int Add(int x, int y) => x + y;

    private int Twice(int x) => x * 2;

    private long Twice(long x) => x * 2;

    private int Sum(params int[] values) => values.Length;

    private int Scale(int x, int factor = 2) => x * factor;

    private T Identity<T>(T value) => value;

    [Conditional("DEBUG")]
    private void Trace(string line) => Console.WriteLine(line);

    // var a = items.Select(x => Convert(x));
    private string text = "var a = items.Select(x => Convert(x));";
}
