using Microsoft.AspNetCore.Builder;

var builder = WebApplication.CreateBuilder(args);
var app = builder.Build();

app.Use(async (context, next) =>
{
    var accept = context.Request.Headers.Accept.ToString();
    if (accept == "text/html" || accept.Contains("text/html") || accept is "application/xhtml+xml")
    {
        context.Response.StatusCode = 406;
        return;
    }

    switch (accept)
    {
        case "text/html":
            break;
    }

    await next();
});
app.Run();
