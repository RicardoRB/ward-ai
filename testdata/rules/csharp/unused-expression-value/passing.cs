using System.Collections.Generic;
using System.Threading.Tasks;

class Jobs
{
    int Compute() { return 1; }
    void Log() { }
    Task Later() { return Task.CompletedTask; }

    async Task Run(List<int> items)
    {
        Log();
        items.Add(1);
        items.Clear();
        _ = Compute();
        int kept = Compute();
        var other = Compute();
        await Later();
        Missing();
        items.Unknown();
        Compute()++;
    }
}
