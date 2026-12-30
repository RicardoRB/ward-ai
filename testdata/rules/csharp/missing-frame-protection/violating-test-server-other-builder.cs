using Microsoft.AspNetCore.Builder;
using Microsoft.AspNetCore.Hosting;
using Microsoft.AspNetCore.TestHost;

var builder = WebApplication.CreateBuilder(args);
var probe = WebApplication.CreateBuilder(args);
probe.WebHost.UseTestServer();
var app = builder.Build();
app.MapShop();
app.Run();
