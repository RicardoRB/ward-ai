use std::os::unix::fs::PermissionsExt;

fn open(permissions: &mut std::fs::Permissions) {
    permissions.set_mode(0o644);
}

fn build() -> std::fs::Permissions {
    std::fs::Permissions::from_mode(0o755)
}

fn other(permissions: &mut std::fs::Permissions, bits: u32) {
    permissions.set_mode(bits);
}

fn text() -> &'static str {
    "p.set_mode(644)"
}
// p.set_mode(644)
