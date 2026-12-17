use std::os::unix::fs::PermissionsExt;

fn open(permissions: &mut std::fs::Permissions) {
    permissions.set_mode(644);
}

fn build() -> std::fs::Permissions {
    std::fs::Permissions::from_mode(755)
}
