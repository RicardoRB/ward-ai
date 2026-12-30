import { client } from "client-package";

client.send().catch((error) => log(error));
client.send().then(done, (error) => log(error));
