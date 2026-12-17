using System;
using Microsoft.Extensions.Logging;

public class Worker
{
    private readonly ILogger<Worker> logger;

    public Worker(ILogger<Worker> logger)
    {
        this.logger = logger;
    }

    public void Run(ILogger log, string name)
    {
        log.LogInformation("started");
        log.LogWarning("slow {Name}", name);
    }
}
