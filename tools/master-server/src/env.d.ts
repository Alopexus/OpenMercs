// Bindings the generated `worker-configuration.d.ts` cannot know: a secret
// that is optional (without it the report relay is off), set with
// `wrangler secret put GITHUB_TOKEN` by the owner. Never written in a file.
declare namespace Cloudflare {
  interface Env {
    GITHUB_TOKEN?: string;
  }
}
