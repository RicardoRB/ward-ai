using Microsoft.AspNetCore.Builder;
using Microsoft.Extensions.Hosting;

public static class Docs
{
    public static WebApplication MapApiDocs(this WebApplication app)
    {
        app.MapOpenApi();
        if (!app.Environment.IsDevelopment())
        {
            app.UseHsts();
        }
        else
        {
            app.MapScalarApiReference();
            app.MapGet("/", () => Results.Content("<a href='/scalar'>docs</a>", "text/html"));
        }

        return app;
    }
}
