fn encrypt(rsa: &Rsa<Public>, data: &[u8], out: &mut [u8]) {
    let text = "Padding::NONE";
    // Padding::NONE
    let _ = rsa.public_encrypt(data, out, Padding::PKCS1_OAEP);
    let _ = text;
}
