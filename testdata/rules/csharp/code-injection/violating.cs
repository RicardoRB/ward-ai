using Microsoft.CodeAnalysis.CSharp.Scripting;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public async Task<object> Run()
    {
        var code = Request.Query["code"];
        return await CSharpScript.EvaluateAsync(code);
    }

    public object Build()
    {
        var code = Request.Form["code"];
        return CSharpScript.Create("var x = " + code + ";");
    }

    public async Task<object> Relay()
    {
        var code = Request.Query["code"];
        return await Evaluate(code);
    }

    private Task<object> Evaluate(string source)
    {
        return CSharpScript.EvaluateAsync(source);
    }
}
