using Microsoft.Extensions.Logging;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public void Note(ILogger logger)
    {
        var user = Request.Query["user"];
        logger.LogInformation("login of " + user);
    }

    public void Fail(ILogger logger)
    {
        var user = Request.Form["user"];
        logger.LogWarning($"rejected {user}");
    }

    public void Relay(ILogger logger)
    {
        var user = Request.Query["user"];
        Write(logger, user);
    }

    private void Write(ILogger logger, string text)
    {
        logger.LogError(text);
    }

    public void Other(ILogger logger)
    {
        var user = Request.Query["user"];
        logger.LogInformation("login of " + user.Replace("a", "b"));
    }
}
