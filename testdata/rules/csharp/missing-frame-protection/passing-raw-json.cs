using Microsoft.AspNetCore.Builder;

var builder = WebApplication.CreateBuilder(args);
var app = builder.Build();

app.UseExceptionHandler(errors => errors.Run(async context =>
{
    context.Response.ContentType = "application/json";
    await context.Response.WriteAsync("{}");
}));
app.MapGet("/ready", (HttpContext context) => context.Response.WriteAsJsonAsync(new { ok = true }));
app.Run();
