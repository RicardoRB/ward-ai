password = get_password()
token = ".".join(parts)
password_field_name = "password2"
token_header = "X-Token"
secret_label = "Secret"
# password = "secret"
_quoted = 'password = "secret"'
tokenizer_model = "gpt-4"
tokenizer = "bert-base"
tokenizer_path = "models/tokenizer.json"
secretary_name = "alice"
secretariat = "front desk"
