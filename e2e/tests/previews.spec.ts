// What a session's link shows in chat apps, which read the page signed out.
import { sessionFor, startDay } from "./board";
import { expect, test } from "./support";

const tags = (html: string) =>
  Object.fromEntries(
    [...html.matchAll(/<meta property="(og:[a-z_]+)" content="([^"]*)"/g)].map(([, name, content]) => [name, content]),
  );

test("a session's link tells chat apps how the game stands, and nothing hidden", async ({ page, address, request }) => {
  const code = await sessionFor(page, address);
  const signedOut = async (path: string) => (await request.get(path)).text();

  expect(tags(await signedOut(`/sessions/${code}`))).toEqual({
    "og:site_name": "LOTS",
    "og:title": "Night at Gull Rock · LOTS",
    "og:description": "Being set up · 8 players · 8 seats free",
    "og:type": "website",
  });

  await startDay(page);
  // Only how the game stands: no names, and no characters.
  expect(tags(await signedOut(`/sessions/${code}`))).toEqual({
    "og:site_name": "LOTS",
    "og:title": "Night at Gull Rock · LOTS",
    "og:description": "Day 1 · 8 of 8 alive · 8 seats free",
    "og:type": "website",
  });

  // A code that opens nothing looks like any other page, and so do pages for
  // someone signed in, who doesn't need them.
  expect(tags(await signedOut("/sessions/bbbb-bbbb"))).toEqual({});
  expect(tags(await (await page.request.get(`/sessions/${code}`)).text())).toEqual({});

  // Previews tell which codes open a session, so there are only so many an hour.
  for (let i = 0; i < 60; i++) await signedOut(`/sessions/${code}`);
  expect(tags(await signedOut(`/sessions/${code}`))).toEqual({});
});
