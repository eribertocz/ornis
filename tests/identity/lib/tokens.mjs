// What a module sees of a token.

/** The claims of a signed token, its signature not checked: these tests read what the provider wrote. */
export function claims(token) {
  return JSON.parse(Buffer.from(token.split(".")[1], "base64url").toString("utf8"));
}
