using System.Security.Cryptography;
using System.Text;

public class Encryption
{
    private static readonly byte[] Shared = Load();
    private readonly byte[] stored;

    public byte[] Random(byte[] key, byte[] data)
    {
        using var aes = Aes.Create();
        aes.GenerateIV();
        using var encryptor = aes.CreateEncryptor(key, aes.IV);
        return encryptor.TransformFinalBlock(data, 0, data.Length);
    }

    public byte[] Generated(byte[] key, byte[] data)
    {
        using var aes = Aes.Create();
        var iv = RandomNumberGenerator.GetBytes(16);
        using var encryptor = aes.CreateEncryptor(key, iv);
        return encryptor.TransformFinalBlock(data, 0, data.Length);
    }

    public byte[] Default(byte[] key, byte[] data)
    {
        using var aes = Aes.Create();
        aes.Key = key;
        using var encryptor = aes.CreateEncryptor();
        return encryptor.TransformFinalBlock(data, 0, data.Length);
    }

    public byte[] Parameter(byte[] key, byte[] iv, byte[] data)
    {
        using var aes = Aes.Create();
        using var encryptor = aes.CreateEncryptor(key, iv);
        return encryptor.TransformFinalBlock(data, 0, data.Length);
    }

    public byte[] Sized(byte[] key, byte[] data, int size)
    {
        using var aes = Aes.Create();
        var iv = new byte[size];
        RandomNumberGenerator.Fill(iv);
        using var encryptor = aes.CreateEncryptor(key, iv);
        return encryptor.TransformFinalBlock(data, 0, data.Length);
    }

    public byte[] FromField(byte[] key, byte[] data)
    {
        using var aes = Aes.Create();
        using var encryptor = aes.CreateEncryptor(key, stored);
        return encryptor.TransformFinalBlock(data, 0, data.Length);
    }

    public byte[] FromLoader(byte[] key, byte[] data)
    {
        using var aes = Aes.Create();
        using var encryptor = aes.CreateEncryptor(key, Shared);
        return encryptor.TransformFinalBlock(data, 0, data.Length);
    }

    public byte[] Reassigned(byte[] key, byte[] data)
    {
        using var aes = Aes.Create();
        aes.IV = new byte[16];
        aes.IV = RandomNumberGenerator.GetBytes(16);
        using var encryptor = aes.CreateEncryptor();
        return encryptor.TransformFinalBlock(data, 0, data.Length);
    }

    public byte[] Decrypt(byte[] key, byte[] data)
    {
        using var aes = Aes.Create();
        using var decryptor = aes.CreateDecryptor(key, new byte[16]);
        return decryptor.TransformFinalBlock(data, 0, data.Length);
    }

    public byte[] Unknown(Vendor.Cipher cipher, byte[] key)
    {
        return cipher.CreateEncryptor(key, new byte[16]);
    }

    public byte[] Direct(byte[] key, byte[] data)
    {
        using var aes = Aes.Create();
        using var encryptor = aes.CreateEncryptor(key, new byte[16]);
        aes.IV = new byte[] { 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16 };
        return encryptor.TransformFinalBlock(data, 0, data.Length);
    }

    private static byte[] Load() => new byte[16];
}
