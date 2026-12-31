using Microsoft.AspNetCore.Http;

public static class Embedding
{
    public static void Allow(HttpResponse response)
    {
        response.Headers["X-Frame-Options"] = "ALLOWALL";
    }
}
