using Microsoft.AspNetCore.Mvc;

[ApiController]
public class PhotosController : ControllerBase
{
    [HttpGet("/photos")]
    public IActionResult Get(byte[] data)
    {
        var type = TypeOf(".png");
        return data.Length > 0 ? File(data, type) : Content("{}", "application/json");
    }

    private static string TypeOf(string extension) => extension switch
    {
        ".png" => "image/png",
        _ => "application/octet-stream",
    };
}
