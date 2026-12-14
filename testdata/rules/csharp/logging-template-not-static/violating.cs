using System;
using Microsoft.Extensions.Logging;

public class Worker
{
    public void Run(ILogger log, string name, Exception ex)
    {
        log.LogInformation($"started {name}");
        log.LogError(ex, $"failed {name}");
        log.LogWarning("slow " + Describe(name));
        log.LogDebug(string.Format("value {0}", name));
    }

    private string Describe(string value) => value;
}
