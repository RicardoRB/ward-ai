def connect(client, policy):
    client.set_missing_host_key_policy(policy.AutoAddPolicy())
