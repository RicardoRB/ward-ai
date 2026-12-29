using Microsoft.AspNetCore.Builder;
using Microsoft.AspNetCore.Hosting;
using Microsoft.AspNetCore.TestHost;

var builder = WebApplication.CreateBuilder(args);
var fixture = new Fixture();
fixture.UseTestServer();
var app = builder.Build();
app.MapShop();
app.Run();
