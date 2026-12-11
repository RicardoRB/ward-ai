using Microsoft.IdentityModel.Tokens;

public class Tokens
{
    public TokenValidationParameters Create()
    {
        return new TokenValidationParameters { ValidateIssuerSigningKey = false, ValidateLifetime = true };
    }

    public void Relax(TokenValidationParameters parameters)
    {
        parameters.RequireSignedTokens = false;
    }
}
