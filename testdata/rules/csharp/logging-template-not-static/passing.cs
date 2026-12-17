using System;
using Microsoft.Extensions.Logging;

public class Worker
{
    private const string Template = "started {Name}";
    private const string Prefix = "job ";

    public void Run(ILogger log, string name, Exception ex)
    {
        log.LogInformation("started {Name}", name);
        log.LogError(ex, "failed {Name}", name);
        log.LogInformation($"constant text");
        log.LogInformation(Template, name);
        log.LogInformation(Prefix + "done");
        log.LogInformation("a" + "b");
        Console.WriteLine($"not a logger {name}");
    }
}
