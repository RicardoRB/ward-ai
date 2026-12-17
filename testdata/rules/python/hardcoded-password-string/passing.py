password = get_password()
token = ".".join(parts)
password_field_name = "password2"
token_header = "X-Token"
secret_label = "Secret"
# password = "secret"
_quoted = 'password = "secret"'
