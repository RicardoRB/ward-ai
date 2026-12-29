using System.Collections.Generic;
using System.Collections.Immutable;
using System.Linq;
using System.Text;

public class Tags
{
    private readonly HashSet<string> seen = new HashSet<string>();

    public bool Check(List<string> names, IImmutableSet<string> frozen, ImmutableHashSet<string> set, string[] parts, IEnumerable<string> items, Dictionary<string, int> counts, Router router, ILogger logger, StringBuilder sb, string text)
    {
        // Each of these takes a string by meaning: the elements and the keys are strings.
        var found = seen.Contains("3") || names.Contains("a") || frozen.Contains("b") || set.Contains("c");
        var linq = parts.Contains("d") || items.Contains("e") || counts.ContainsKey("f") || names.IndexOf("g") > 0;
        var own = router.StartsWith("/") || router.Contains("x") || router.IndexOf("y") > 0;
        logger.Append("z");
        sb.Insert(0, "a");
        var length = text.Contains("tab") || text.StartsWith("");
        return found && linq && own && length;
    }
}

public class Router
{
    public bool StartsWith(string prefix) => prefix.Length > 0;

    public bool Contains(string segment) => segment.Length > 0;

    public int IndexOf(string segment) => segment.Length;
}

public interface ILogger
{
    void Append(string line);
}

public class Unknown
{
    // The receiver is of a type the project does not show.
    public bool Check(Outside.Value value) => value.Contains("a") || value.IndexOf("b") > 0;
}
