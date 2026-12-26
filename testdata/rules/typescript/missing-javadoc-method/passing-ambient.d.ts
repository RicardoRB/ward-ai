declare module "lib" {
  export class Handler {
    afterRendered?(): void;
    beforeRendered(): void;
  }
}

export declare class Server {
  static create(): Server;
}

export class Client {
  close(): void;
}
