using System;
using System.Reflection;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public object Create()
    {
        var type = Type.GetType("Shop.Reports.Daily");
        return Activator.CreateInstance(type);
    }

    public Assembly Load()
    {
        return Assembly.Load("Shop.Plugins");
    }

    public string Show()
    {
        var name = Request.Query["type"];
        // Type.GetType(name)
        return "Type.GetType(" + name + ")";
    }
}
