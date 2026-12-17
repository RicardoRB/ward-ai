using System;
using System.Reflection;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public object Create()
    {
        var name = Request.Query["type"];
        var type = Type.GetType(name);
        return Activator.CreateInstance(type);
    }

    public Assembly Load()
    {
        var name = Request.Query["assembly"];
        return Assembly.Load(name);
    }

    public object Relay()
    {
        var name = Request.Query["type"];
        return Make(name);
    }

    private object Make(string typeName)
    {
        return Activator.CreateInstance("Plugins", typeName);
    }
}
