// The messages between the page and the worker that runs the core (docs/web-build.md).

export interface Request {
  id: number;
  method: string;
  args: Record<string, unknown>;
}

export interface Response {
  id: number;
  result?: unknown;
  error?: string;
  /** Files a command produced for the page to offer as downloads. */
  downloads?: { name: string; bytes: Uint8Array }[];
}
