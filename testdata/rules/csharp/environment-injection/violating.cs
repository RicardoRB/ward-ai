using System;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public void Set()
    {
        var name = Request.Query["name"];
        Environment.SetEnvironmentVariable(name, "1");
    }

    public void Value()
    {
        var value = Request.Query["value"];
        Environment.SetEnvironmentVariable("LOG_LEVEL", value);
    }

    public void Relay()
    {
        var value = Request.Query["value"];
        Store(value);
    }

    private void Store(string text)
    {
        Environment.SetEnvironmentVariable("SESSION", text);
    }
}
