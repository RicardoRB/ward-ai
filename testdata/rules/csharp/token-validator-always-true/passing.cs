using Microsoft.IdentityModel.Tokens;

public class Tokens
{
    public void Run(TokenValidationParameters parameters)
    {
        parameters.AudienceValidator = (audiences, token, tvp) => audiences != null;
        parameters.LifetimeValidator = (before, expires, token, tvp) =>
        {
            if (expires == null)
            {
                return false;
            }

            return true;
        };
        parameters.IssuerValidator = (issuer, token, tvp) => issuer;
    }

    // parameters.AudienceValidator = (a, t, v) => true;
    private string text = "parameters.AudienceValidator = (a, t, v) => true;";
}
