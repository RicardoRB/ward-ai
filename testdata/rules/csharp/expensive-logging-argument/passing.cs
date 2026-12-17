using System;
using System.Text.Json;
using Microsoft.Extensions.Logging;

public sealed class Worker
{
    private readonly ILogger logger;

    public Worker(ILogger logger) => this.logger = logger;

    public void Run(object payload, Exception failure, string name, int count)
    {
        logger.LogInformation("plain {Name} {Count}", name, count);
        logger.LogInformation("members {Message} {Length}", failure.Message, name.Length);
        logger.LogInformation("names {Name}", nameof(Run));
        logger.LogInformation("type {Type}", payload.GetType());
        logger.LogInformation("nothing to format");
        logger.LogError(failure, "failed");

        if (logger.IsEnabled(LogLevel.Debug))
        {
            logger.LogDebug("payload {Payload}", JsonSerializer.Serialize(payload));
        }

        if (logger.IsEnabled(LogLevel.Trace) && payload is not null)
            logger.LogTrace("state {State}", Describe(payload));
    }

    public void Early(object payload)
    {
        if (!logger.IsEnabled(LogLevel.Debug))
        {
            return;
        }

        logger.LogDebug("state {State}", Describe(payload));
    }

    // A call that is not a logger call keeps its arguments.
    public void Other(Notifier notifier, object payload) => notifier.LogInformation("payload {Payload}", Describe(payload));

    private static string Describe(object value) => value.ToString() ?? "";
}

public sealed class Notifier
{
    public void LogInformation(string template, string value) { }
}
