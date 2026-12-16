// A stand-in for Discord's sign-in, so tests never reach the real one. Its
// approval page has a field for who you are.
import { createServer } from "node:http";
import { randomUUID } from "node:crypto";

const people = new Map();
const html = (body) => `<!DOCTYPE html><title>Fake Discord</title>${body}`;

createServer(async (request, response) => {
  const url = new URL(request.url, "http://127.0.0.1");
  const json = (status, body) =>
    response.writeHead(status, { "Content-Type": "application/json" }).end(JSON.stringify(body));
  const back = (added) => {
    const to = new URL(url.searchParams.get("redirect_uri"));
    to.searchParams.set("state", url.searchParams.get("state"));
    for (const [name, value] of Object.entries(added)) to.searchParams.set(name, value);
    response.writeHead(302, { Location: to.href }).end();
  };
  if (url.pathname === "/oauth2/authorize") {
    const hidden = [...url.searchParams]
      .map(([name, value]) => `<input type="hidden" name="${name}" value="${value}">`)
      .join("");
    response.writeHead(200, { "Content-Type": "text/html" }).end(
      html(`<form action="/answer">${hidden}<label>Discord ID <input name="id"></label>
        <button name="answer" value="yes">Authorize</button>
        <button name="answer" value="no">Cancel</button></form>`),
    );
  } else if (url.pathname === "/answer") {
    if (url.searchParams.get("answer") !== "yes") return back({ error: "access_denied" });
    const code = randomUUID();
    people.set(code, url.searchParams.get("id"));
    back({ code });
  } else if (url.pathname === "/api/oauth2/token") {
    let body = "";
    for await (const part of request) body += part;
    const id = people.get(new URLSearchParams(body).get("code"));
    if (!id) return json(400, { error: "invalid_grant" });
    json(200, { access_token: id, token_type: "Bearer", expires_in: 604800, scope: "identify" });
  } else if (url.pathname === "/api/v10/users/@me") {
    const id = request.headers.authorization?.replace("Bearer ", "");
    json(200, { id, username: "fake-username" });
  } else {
    response.writeHead(200).end("ok");
  }
}).listen(4199, "127.0.0.1");
