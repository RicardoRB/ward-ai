public class Tokens
{
    public object Make()
    {
        var parameters = new TokenValidationParameters { ValidateAudience = false, ValidateIssuer = true };
        parameters.ValidateLifetime = false;
        return parameters;
    }
}
