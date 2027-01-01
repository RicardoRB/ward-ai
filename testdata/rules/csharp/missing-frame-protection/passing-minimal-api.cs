using Microsoft.AspNetCore.Builder;

var builder = WebApplication.CreateBuilder(args);
var app = builder.Build();

app.UseHttpsRedirection();
app.UseAuthorization();
app.MapGet("/todos", () => new[] { "a" });
app.MapPost("/todos", (string title) => Results.Created("/todos/1", title)).WithName("Add").Produces<string>();
app.Run();
