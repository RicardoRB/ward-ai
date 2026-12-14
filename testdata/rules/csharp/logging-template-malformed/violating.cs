using System;
using Microsoft.Extensions.Logging;

public class Worker
{
    public void Run(ILogger log, string name, int count, Exception ex)
    {
        log.LogInformation("started {0}", name);
        log.LogInformation("started {12:N2}", name);
        log.LogError(ex, "bad {Name", name);
        log.LogInformation("bad }", name);
        log.LogInformation("nested {Na{me}}", name);
    }
}
