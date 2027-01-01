using Microsoft.AspNetCore.Builder;

var builder = WebApplication.CreateBuilder(args);
var app = builder.ConfigureServices();
app.UseAcmeDashboard();
app.Run();
