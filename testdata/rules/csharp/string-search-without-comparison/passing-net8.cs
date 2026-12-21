using System.Collections.Generic;
using System.Linq;

public class NotStringsEither
{
    public class Token
    {
        public bool StartsWith(string text) => text.Length > 0;
    }

    public bool Check(IList<Token> tokens, List<string> list)
    {
        var own = tokens.Any(t => t.StartsWith("d"));
        var lengths = list.Where(word => word.Length > 3).Select(word => word.Length);
        return own || lengths.Any(length => length > 5);
    }
}
