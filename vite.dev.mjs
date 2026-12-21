import { resolve } from "node:path";

export default {
  server: {
    host: "127.0.0.1",
    port: 1420,
    strictPort: true,
    fs: { strict: true, allow: [resolve("src"), resolve("node_modules")] },
  },
};
