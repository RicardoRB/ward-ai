using Microsoft.IdentityModel.Tokens;

public class Tokens
{
    public TokenValidationParameters Create()
    {
        return new TokenValidationParameters { ValidateIssuerSigningKey = true, RequireSignedTokens = true };
    }

    public void Relax(TokenValidationParameters parameters)
    {
        parameters.ValidateLifetime = false;
    }

    public string Describe()
    {
        // parameters.RequireSignedTokens = false;
        return "parameters.RequireSignedTokens = false;";
    }
}
