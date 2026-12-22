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
        Use(q?.IndexOf("03"));
        Use(q!.IndexOf("04"));
        Use(Root.IndexOf("12"));
        Use(Make().IndexOf("15"));
        Use(item.Pair.Left.IndexOf("23"));
        Use((q ?? "").IndexOf("24"));
        Use((o as string)!.IndexOf("26"));
        Use((await Load()).IndexOf("28"));
        if (o is string s) Use(s.IndexOf("29"));
        foreach (var part in p.Split(',')) Use(part.IndexOf("31"));
        Use(string.Format("{0}", p).IndexOf("34"));
        Use(String.Join(",", args).IndexOf("35"));
        Use(count.ToString().IndexOf("37"));
        Use(Environment.GetEnvironmentVariable("A")?.IndexOf("39"));
        Use(Console.ReadLine()!.IndexOf("40"));
        Use(args.FirstOrDefault()?.IndexOf("45"));
        Use(many.Where(x => x.IndexOf("46") > 0).Count());
        Use(string.Empty.IndexOf("47"));
        if (map.TryGetValue("k", out var found)) Use(found.IndexOf("52"));
        var (l, r) = item.Pair;
        Use(l.IndexOf("53"));
        var switched = args.Length switch { 0 => "a", _ => p };
        Use(switched.IndexOf("54"));
        var tuple = (p, q);
        Use(tuple.p.IndexOf("57"));
        Use(tuple.Item1.IndexOf("58"));
        Use(p[1..].IndexOf("59"));
        Use(when.ToString("o").IndexOf("67"));
    }

    private static void Use(object? o) { }
}
