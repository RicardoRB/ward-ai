using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using static Names;

public static class Names
{
    public static string Root = "r";
    public static string Make() => "m";
}

public record Item((string Left, string Right) Pair);

public class Probe
{
    public Task<string> Load() => Task.FromResult("a");

    public async Task Run(string p, string? q, string[] args, IEnumerable<string> many, object o, Item item, Dictionary<string, string> map, DateTime when, int count)
    {
        Use(q?.IndexOf("03", StringComparison.Ordinal));
        Use(q?.Length);
        Use(args?.ToList().IndexOf("04"));
        Use(args!.ToList().IndexOf("04"));
        Use(Array.IndexOf(args, "05"));
        Use((o ?? p).ToString());
        if (o is List<string> list) Use(list.IndexOf("29"));
        foreach (var part in p.Split(',').ToList()) Use(part.Length);
        var (l, r) = (args.ToList(), many.ToList());
        Use(l.IndexOf("53"));
        var switched = args.Length switch { 0 => "a", _ => o };
        Use(switched.ToString());
        var tuple = (args.ToList(), count);
        Use(tuple.Item1.IndexOf("58"));
        Use(p[1..].Length);
        if (map.TryGetValue("k", out var found)) Use(found.Length);
    }

    private static void Use(object? o) { }
}
