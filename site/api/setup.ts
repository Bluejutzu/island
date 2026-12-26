// Passes the newest installer on from GitHub. A browser may open that link, but isn't allowed to
// see how far along it is, so this is what makes the progress on the buttons a real one.

const SETUP = "https://github.com/Bluejutzu/island/releases/latest/download/Island-Setup.exe";

export async function GET() {
  const from = await fetch(SETUP);
  if (!from.ok || !from.body) return new Response("GitHub has no installer right now", { status: 502 });
  const size = from.headers.get("content-length");
  return new Response(from.body, {
    headers: {
      "content-type": "application/octet-stream",
      "content-disposition": 'attachment; filename="Island-Setup.exe"',
      "cache-control": "public, max-age=0, s-maxage=60",
      ...(size && { "content-length": size, "x-size": size }),
    },
  });
}
