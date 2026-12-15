using System;
using System.Collections.Generic;

class Lists
{
    void Run()
    {
        var numbers = new List<int>();
        numbers.Add(1);
        numbers.Add(2);

        Dictionary<string, int> ages = new Dictionary<string, int>();
        ages.Add("a", 1);

        var seen = new HashSet<string>(StringComparer.Ordinal);
        seen.Add("x");
    }
}
