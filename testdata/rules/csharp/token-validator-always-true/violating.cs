using Microsoft.IdentityModel.Tokens;

public class Tokens
{
    public void Run(TokenValidationParameters parameters)
    {
        parameters.AudienceValidator = (audiences, token, tvp) => true;
        parameters.LifetimeValidator = (before, expires, token, tvp) => { return true; };
        var other = new TokenValidationParameters { LifetimeValidator = (a, b, c, d) => true };
        var third = new TokenValidationParameters() { AudienceValidator = (a, b, c) => { return true; } };
    }
}
