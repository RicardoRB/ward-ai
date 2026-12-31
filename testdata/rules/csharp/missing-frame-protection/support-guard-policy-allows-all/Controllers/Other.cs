using Microsoft.AspNetCore.Http;

public static class Embedding
{
    public static void Allow(HttpResponse response)
    {
        response.Headers.Append("Content-Security-Policy", "frame-ancestors *");
    }
}
