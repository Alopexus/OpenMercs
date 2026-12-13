// A stand-in for the issue tracker's API, for running the report relay on this
// machine: it takes `POST /repos/<owner>/<name>/issues`, keeps what it was
// sent and answers as the tracker does (201 with `number` and `html_url`).
// `GET /recorded` lists what it was sent. It binds 127.0.0.1 only and holds
// no credential: whatever Authorization header arrives is recorded, not checked.
//
//   node dev/github-stand-in.mjs [port]      (default 8788)

import http from "node:http";

export function standIn() {
  const recorded = [];
  const server = http.createServer((req, res) => {
    const chunks = [];
    req.on("data", (c) => chunks.push(c));
    req.on("end", () => {
      const url = new URL(req.url ?? "/", "http://127.0.0.1");
      if (req.method === "GET" && url.pathname === "/recorded") {
        res.writeHead(200, { "Content-Type": "application/json" });
        res.end(JSON.stringify(recorded));
        return;
      }
      const match = /^\/repos\/([^/]+)\/([^/]+)\/issues$/.exec(url.pathname);
      if (req.method !== "POST" || !match) {
        res.writeHead(404, { "Content-Type": "application/json" });
        res.end(JSON.stringify({ message: "Not Found" }));
        return;
      }
      const number = recorded.length + 1;
      recorded.push({
        repo: `${match[1]}/${match[2]}`,
        authorization: req.headers.authorization ?? null,
        userAgent: req.headers["user-agent"] ?? null,
        issue: JSON.parse(Buffer.concat(chunks).toString("utf8")),
      });
      const { port } = server.address();
      res.writeHead(201, { "Content-Type": "application/json" });
      res.end(JSON.stringify({ number, html_url: `http://127.0.0.1:${port}/${match[1]}/${match[2]}/issues/${number}` }));
    });
  });
  return { server, recorded };
}

if (import.meta.url === `file:///${process.argv[1].replaceAll("\\", "/")}`) {
  const port = Number(process.argv[2] ?? 8788);
  const { server } = standIn();
  server.listen(port, "127.0.0.1", () => console.log(`tracker stand-in on http://127.0.0.1:${port}`));
}
