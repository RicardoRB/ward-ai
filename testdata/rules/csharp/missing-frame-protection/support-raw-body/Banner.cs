using Microsoft.AspNetCore.Http;
using System.Text;
using System.Threading.Tasks;

public class Banner
{
    public async Task InvokeAsync(HttpContext context)
    {
        var response = context.Response;
        var bytes = Encoding.UTF8.GetBytes("<p>hello</p>");
        await response.Body.WriteAsync(bytes);
    }
}
