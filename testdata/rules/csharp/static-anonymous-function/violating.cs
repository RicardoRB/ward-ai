using System;
using System.Collections.Generic;
using System.Linq;

class Filters
{
    private int limit = 10;

    public List<int> Positive(List<int> numbers)
    {
        Func<int, int> plusOne = x => x + 1;
        Func<int, bool> isEven = delegate (int n) { return n % 2 == 0; };
        Action<string> print = (string s) => Console.WriteLine(s);
        return numbers.Where(n => n > 0).Select(n => n * 2).ToList();
    }
}
