public class Keys
{
    public byte[] Derive(string secret, byte[] salt)
    {
        // new PasswordDeriveBytes(secret, salt);
        var text = "new PasswordDeriveBytes(secret, salt)";
        return Rfc2898DeriveBytes.Pbkdf2(secret, salt, 600000, HashAlgorithmName.SHA256, 16);
    }
}
