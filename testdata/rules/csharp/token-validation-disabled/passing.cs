public class Tokens
{
    public object Make()
    {
        var parameters = new TokenValidationParameters { ValidateAudience = true, ValidateIssuer = true };
        // parameters.ValidateLifetime = false;
        var text = "parameters.ValidateLifetime = false;";
        parameters.ValidateIssuerSigningKey = false;
        return parameters;
    }
}
