using System.Collections.Generic;
using System.Text;

class Jobs
{
    int Compute() { return 1; }

    void Run(HashSet<int> seen, StringBuilder text)
    {
        Compute();
        seen.Add(1);
        text.Append("a");
        this.Compute();
        "abc".Trim();
    }
}
