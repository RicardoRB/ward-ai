using Microsoft.Extensions.Logging;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public void Note(ILogger logger)
    {
        logger.LogInformation("login");
    }

    public void Count(ILogger logger)
    {
        var count = int.Parse(Request.Query["count"]);
        logger.LogInformation("count " + count);
    }

    public void Clean(ILogger logger)
    {
        var user = Request.Query["user"];
        logger.LogInformation("login of " + user.Replace("\n", "").Replace("\r", ""));
    }

    public void Endings(ILogger logger)
    {
        var user = Request.Query["user"];
        logger.LogInformation("login of " + user.ReplaceLineEndings(" "));
    }

    public string Show()
    {
        var user = Request.Query["user"];
        // logger.LogInformation("login of " + user);
        return "logger.LogInformation(login of " + user + ")";
    }
}
