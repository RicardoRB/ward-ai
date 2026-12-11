using System;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public void Set()
    {
        Environment.SetEnvironmentVariable("LOG_LEVEL", "debug");
    }

    public void Number()
    {
        var count = int.Parse(Request.Query["count"]);
        Environment.SetEnvironmentVariable("WORKERS", count.ToString());
    }

    public string Show()
    {
        var value = Request.Query["value"];
        // Environment.SetEnvironmentVariable("A", value);
        return "Environment.SetEnvironmentVariable(A, " + value + ")";
    }
}
