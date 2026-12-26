using System;
using System.Collections.Generic;

public class Paths
{
    public bool Check(string path, string prefix)
    {
        var a = path.StartsWith("/api", StringComparison.Ordinal);
        var b = path.StartsWith(prefix);
        var c = path.Contains("x");
        var d = path.StartsWith('/');
        var e = path.IndexOf("x") >= 0;
        return a && b && c && d && e;
    }

    // path.StartsWith("/api");
    private string text = "path.StartsWith(\"/api\");";
}

public class Receivers
{
    private readonly List<string> items = new();

    public record Entry(string Name, IReadOnlyList<string> Keys);

    public int Check(Entry entry, ReadOnlySpan<byte> buffer, Missing.Package.Parser parser, IList<string> list)
    {
        List<string> calls = new();
        ReadOnlySpan<byte> line = buffer;
        var total = calls.IndexOf("open") + calls.LastIndexOf("close") + items.IndexOf("x");
        total += entry.Keys.ToString().Length + list.IndexOf("y");
        total += line.IndexOf("#"u8) + line.LastIndexOf("#"u8);
        var comment = line.StartsWith("#"u8) || line.EndsWith("#"u8) || buffer.StartsWith("//"u8);
        var unknown = parser.Source.StartsWith("a") || parser.Find("b").IndexOf("c") > 0;
        return comment || unknown ? total : 0;
    }
}

public class NotStrings
{
    public class Token
    {
        public bool StartsWith(string text) => text.Length > 0;
    }

    public Token Current { set { var seen = value.StartsWith("t"); } }

    public bool Check(IList<Token> tokens, List<string> list, string[] names)
    {
        var a = tokens[0].StartsWith("a");
        foreach (var token in tokens)
        {
            a = token.StartsWith("b");
        }
        foreach (var word in list)
        {
            a = word.StartsWith("c", StringComparison.Ordinal);
        }
        var slice = list[1..].IndexOf("x");
        return a || names.Length > slice;
    }
}
