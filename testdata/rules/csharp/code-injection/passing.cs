using Microsoft.CodeAnalysis.CSharp.Scripting;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public async Task<object> Run()
    {
        return await CSharpScript.EvaluateAsync("1 + 2");
    }

    public async Task<object> Number()
    {
        var count = int.Parse(Request.Query["count"]);
        return await CSharpScript.EvaluateAsync("1 + " + count);
    }

    public string Show()
    {
        var code = Request.Query["code"];
        // CSharpScript.EvaluateAsync(code)
        return "CSharpScript.EvaluateAsync(" + code + ")";
    }
}
