using System.Net.Mail;

public class Mailer
{
    public SmtpClient Create()
    {
        var client = new SmtpClient("mail.example-shop.test");
        client.EnableSsl = true;
        return client;
    }

    public void Configure(Microsoft.AspNetCore.Authentication.JwtBearer.JwtBearerOptions options)
    {
        options.RequireHttpsMetadata = true;
    }

    public string Describe()
    {
        // client.EnableSsl = false;
        return "client.EnableSsl = false;";
    }
}
