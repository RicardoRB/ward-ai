using System;
using System.Text.Json;
using Microsoft.Extensions.Logging;

public sealed class Worker
{
    private readonly ILogger logger;

    public Worker(ILogger logger) => this.logger = logger;

    public void Run(object payload, Exception failure)
    {
        logger.LogInformation("payload {Payload}", JsonSerializer.Serialize(payload));
        logger.LogDebug("failure {Text}", failure.ToString());
        logger.LogWarning("created {Item}", new Item(payload));
        logger.LogError(failure, "state {State}", Describe(payload), payload);
        logger.LogTrace("size {Size}", Compute().Length);
    }

    private static string Describe(object value) => value.ToString() ?? "";

    private static string Compute() => "x";

    private sealed record Item(object Source);
}
