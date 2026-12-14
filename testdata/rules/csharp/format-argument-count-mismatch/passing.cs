using System;
using Microsoft.Extensions.Logging;

public class Worker
{
    public void Run(ILogger log, string name, int count, Exception ex, object[] values)
    {
        log.LogInformation("started {Name} {Count}", name, count);
        log.LogError(ex, "failed {Name}", name);
        log.LogInformation("none");
        log.LogInformation("array {A} {B}", values);
        log.LogInformation("escaped {{}} {Name}", name);
        var a = string.Format("{0} and {1}", name, count);
        var b = string.Format("{0} {0}", name);
        var c = string.Format("{0,5:N2} {1}", count, name);
        var d = string.Format("text");
        var e = string.Format("{0} {1}", values);
        var f = string.Format("{{0}}");
        Console.WriteLine("{0}");
    }
}
