public class Keys
{
    private const string ApiKeyName = "X-Api-Key";
    public string ClientSecret { get; set; } = "";
    private string signingKey = System.Environment.GetEnvironmentVariable("SIGNING_KEY");

    public void Fill(Client client, string token)
    {
        client.AccessToken = token;
    }

    public string Describe()
    {
        // private const string ApiKey = "changeme-key";
        return "private const string ApiKey = k-12345678;";
    }
}

public class Client
{
    public string AccessToken { get; set; }
    public string ClientSecret { get; set; }
}

public class KeyNames
{
    private const string UserAccessToken = "user_token";
    public void Fill(Client client)
    {
        client.AccessToken = "access_token";
    }
}
