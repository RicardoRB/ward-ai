using System;
using Microsoft.Extensions.Logging;

public class Worker
{
    public void Run(ILogger log, string firstName, int count, Exception ex)
    {
        log.LogInformation("started {name}", firstName);
        log.LogInformation("user {firstName} count {Count}", firstName, count);
        log.LogError(ex, "failed {@item}", firstName);
        log.LogWarning("kept {_id}", count);
    }
}
