using System;
using Microsoft.Extensions.Logging;

public class Worker
{
    public void Run(ILogger log, string name, int count, Exception ex)
    {
        log.LogInformation("started {Name} {Count}", name);
        log.LogInformation("started {Name}", name, count);
        log.LogError(ex, "failed {Name}");
        var a = string.Format("{0} and {1}", name);
        var b = string.Format("{0}", name, count);
    }
}
