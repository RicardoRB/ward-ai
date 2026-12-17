using System;
using Microsoft.Extensions.Logging;

public class Worker
{
    public void Run(ILogger log, string name, int count, Exception ex)
    {
        log.LogInformation("started {Name}", name);
        log.LogInformation("count {Count,5:N2} of {@Total} and {$Raw}", count, count, count);
        log.LogInformation("literal {{braces}} {Name}", name);
        log.LogError(ex, "failed {Name}", name);
        log.LogInformation("no placeholders");
        log.LogInformation("started {name}", name);
        Console.WriteLine("{0} {name}", name);
    }
}
