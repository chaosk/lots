// Puts the adapter, with LiveKit's browser library in it, where LOTS serves files.
import { build } from "esbuild";

await build({
  entryPoints: { voice: "adapter.js", "voice-gate": "gate.js" },
  absWorkingDir: import.meta.dirname,
  outdir: "../app/public",
  bundle: true,
  minify: true,
  format: "esm",
  target: ["chrome120", "firefox120", "safari17"],
  // LiveKit's licence asks to come along.
  legalComments: "inline",
  banner: { js: "/* LOTS. Contains livekit-client, Copyright LiveKit, Inc., Apache License 2.0 */" },
});
