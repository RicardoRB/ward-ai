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
