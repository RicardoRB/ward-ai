using Microsoft.AspNetCore.Builder;

var builder = WebApplication.CreateBuilder(args);
var app = builder.Build();

app.UseMiddleware<Tenant>();
var api = app.MapGroup("/api").RequireAuthorization();
api.MapOrders().WithTags("Orders");
Database.Prepare(app);
await app.SeedAsync();
app.Run();
