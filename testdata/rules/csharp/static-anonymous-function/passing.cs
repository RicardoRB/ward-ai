using System;
using System.Collections.Generic;
using System.Linq;

class Filters
{
    private int limit = 10;
    public int Bonus { get; set; }

    public List<int> Capturing(List<int> numbers, int minimum)
    {
        int offset = 3;
        Func<int, int> usesLocal = x => x + offset;
        Func<int, bool> usesParameter = n => n > minimum;
        Func<int, bool> usesField = n => n < limit;
        Func<int, int> usesProperty = n => n + Bonus;
        Func<int, int> usesThis = n => n + this.limit;
        Func<int, int> alreadyStatic = static n => n + 1;
        Func<int, int> staticDelegate = static delegate (int n) { return n; };
        Func<int, Func<int, int>> nested = a => b => a + b + offset;
        return numbers.Where(n => n > minimum).Select(n => n + Helper(n)).ToList();
    }

    int Helper(int n) { return n; }
}
