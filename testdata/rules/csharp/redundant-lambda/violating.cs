using System;
using System.Collections.Generic;
using System.Linq;

public delegate TResult Mapper<in TInput, out TResult>(TInput value);

public delegate void Printer(string line);

public class Mapping
{
    private readonly Func<int, int> doubled = x => x * 2;
    private readonly Mapper<object, object> mapper;
    private Func<int, int> next;
    private Printer printer;

    public void Run(int[] items, List<string> lines, Func<int, bool> filter)
    {
        var a = items.Select(x => Convert(x));
        Func<string, int> parse = s => Parse(s);
        var b = items.Where(x => IsEven(x));
        var c = items.Where(x => filter(x));
        var d = items.Select(x => doubled(x));
        lines.ForEach(line => Print(line));
        next = x => Convert(x);
        Mapper<object, object> copy = v => mapper(v);
        printer = line => Print(line);
        Use(s => Parse(s));
        Func<int, bool> even = (x) => IsEven(x);
    }

    private void Use(Func<string, int> read) => read("1");

    private int Convert(int x) => x;

    private int Parse(string s) => 1;

    private bool IsEven(int x) => x % 2 == 0;

    private void Print(string line) => Console.WriteLine(line);
}
