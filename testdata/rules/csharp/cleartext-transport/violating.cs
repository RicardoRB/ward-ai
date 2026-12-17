using System.Net.Mail;

public class Mailer
{
    public SmtpClient Create()
    {
        var client = new SmtpClient("mail.example-shop.test");
        client.EnableSsl = false;
        return client;
    }

    public SmtpClient Other()
    {
        return new SmtpClient("mail.example-shop.test") { EnableSsl = false };
    }

    public void Configure(Microsoft.AspNetCore.Authentication.JwtBearer.JwtBearerOptions options)
    {
        options.RequireHttpsMetadata = false;
    }
}
