import { expect, test } from "vitest";
import { decrypt, encrypt, newKey, parseLink, parseShare, serverAddress, shareLink } from "./relay";

test("only secure addresses, or this computer", () => {
  expect(serverAddress("example.com/share")).toBe("https://example.com/share/");
  expect(serverAddress(" https://example.com/share/relay.php ")).toBe("https://example.com/share/");
  expect(serverAddress("http://127.0.0.1:8000")).toBe("http://127.0.0.1:8000/");
  expect(serverAddress("http://example.com")).toBeNull();
  expect(serverAddress("file:///etc")).toBeNull();
  expect(serverAddress("")).toBeNull();
});

test("a link carries the share and its key after the #", () => {
  const key = newKey();
  const link = shareLink("https://example.com/s/", "a".repeat(32), key);
  expect(parseShare(new URL(link).hash)).toEqual({ id: "a".repeat(32), key });
  expect(parseShare("#share=../x.y")).toBeNull();
});

test("what is encrypted opens only with its key and in its place", async () => {
  const key = newKey();
  const text = new TextEncoder().encode("The tide went out.");
  const sealed = await encrypt(key, "share", text);
  expect(new TextDecoder().decode(await decrypt(key, "share", sealed))).toBe("The tide went out.");
  await expect(decrypt(key, "reply", sealed)).rejects.toThrow();
  await expect(decrypt(newKey(), "share", sealed)).rejects.toThrow();
  sealed[20] ^= 1;
  await expect(decrypt(key, "share", sealed)).rejects.toThrow();
});

test("a pasted link says where to go, if it is safe to", () => {
  const key = newKey(), id = "b".repeat(32);
  expect(parseLink(` https://example.com/s/index.html#share=${id}.${key} `)).toEqual({ server: "https://example.com/s/", id, key });
  expect(parseLink(`http://example.com/#share=${id}.${key}`)).toBeNull();
  expect(parseLink("https://example.com/")).toBeNull();
});
