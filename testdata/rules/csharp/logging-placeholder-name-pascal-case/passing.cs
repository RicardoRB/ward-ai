using System;
using Microsoft.Extensions.Logging;

public class Worker
{
    public void Run(ILogger log, string firstName, int count, Exception ex)
    {
        log.LogInformation("started {Name}", firstName);
        log.LogInformation("user {FirstName} count {Count,5:N2}", firstName, count);
        log.LogError(ex, "failed {@Item} {$Raw}", firstName, count);
        log.LogInformation("numbered {0} and broken {Name", count);
        log.LogInformation("literal {{name}} {Name}", firstName);
        Console.WriteLine("{name}");
        string.Format("{name}", firstName);
    }
}
