type Full = AesGcm<Aes128, U12, U16>;
type Default = AesGcm<Aes128, U12>;
type Other = Wrapper<Aes128, U12, U8>;
const TEXT: &str = "AesGcm<Aes128, U12, U8>";
// type Short = AesGcm<Aes128, U12, U4>;
