using System;
using Microsoft.Extensions.Logging;

public static partial class Messages
{
    public static void Started(ILogger log) { }
}

public class Plain
{
    public void Run(ILogger log, Other other, string name)
    {
        Messages.Started(log);
        other.LogInformation("not a logger");
        name.LogWarning("a string, not a logger");
        if (log.IsEnabled(LogLevel.Information)) { }
    }
}

public class Other
{
    public void LogInformation(string message) { }
}

public static class StringLog
{
    public static void LogWarning(this string text, string message) { }
}
