public class Keys
{
    private const string ApiKey = "changeme-key";
    public string ClientSecret { get; set; } = "very-secret-value";
    private string signingKey = "changeme-value";

    public void Fill(Client client)
    {
        client.AccessToken = "changeme-token";
        var other = new Client { ClientSecret = "very-secret-value" };
    }
}

public class Client
{
    public string AccessToken { get; set; }
    public string ClientSecret { get; set; }
}

public class Mixed
{
    public const string Secret = "s3cr3tValue";
    private const string ApiKey = "changeme-api-value";
    public const string SigningKey = "secret1";
}

public class PlaceholderValues
{
    private const string DefaultClientSecret = "secret";
    private const string ClientApiKey = "ApiKey";

    public void Fill(Client client)
    {
        client.ClientSecret = "Secret";
        var other = new Client { ClientSecret = "secret" };
    }
}
