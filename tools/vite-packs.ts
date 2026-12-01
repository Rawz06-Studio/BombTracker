// Serves the official packs of packs/ to the web app: the files under /packs/
// and a listing at /packs/index.json, since a browser cannot list a folder.
// In a build, the same files are copied into dist/packs/.
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative, sep } from "node:path";
import type { Plugin } from "vite";

/** One pack and every file it holds, relative to its folder. */
export interface PackListing {
  id: string;
  files: string[];
}

function filesIn(folder: string, root: string): string[] {
  const files: string[] = [];
  for (const name of readdirSync(folder)) {
    const path = join(folder, name);
    if (statSync(path).isDirectory()) {
      files.push(...filesIn(path, root));
    } else if (name !== ".DS_Store") {
      files.push(relative(root, path).split(sep).join("/"));
    }
  }
  return files;
}

function listPacks(packsFolder: string): PackListing[] {
  return readdirSync(packsFolder)
    .filter((name) => statSync(join(packsFolder, name)).isDirectory())
    .map((id) => ({ id, files: filesIn(join(packsFolder, id), join(packsFolder, id)) }));
}

const CONTENT_TYPES: Record<string, string> = {
  png: "image/png",
  svg: "image/svg+xml",
  webp: "image/webp",
  yaml: "text/yaml; charset=utf-8",
  ttf: "font/ttf",
  otf: "font/otf",
  woff2: "font/woff2",
};

export function packs(packsFolder: string): Plugin {
  return {
    name: "rawztracker-packs",
    configureServer(server) {
      // Tells the page which pack changed, so that it reloads it in place.
      server.watcher.add(packsFolder);
      server.watcher.on("all", (_event, path) => {
        if (!path.startsWith(packsFolder)) {
          return;
        }
        const pack = relative(packsFolder, path).split(sep)[0];
        if (pack !== undefined && pack !== "") {
          server.ws.send({ type: "custom", event: "rawztracker:pack-changed", data: { pack } });
        }
      });
      server.middlewares.use("/packs", (request, response, next) => {
        const path = decodeURIComponent((request.url ?? "/").split("?")[0] ?? "/");
        if (path === "/index.json") {
          response.setHeader("Content-Type", "application/json");
          response.end(JSON.stringify(listPacks(packsFolder)));
          return;
        }
        const file = join(packsFolder, path);
        if (!file.startsWith(packsFolder) || !statSync(file, { throwIfNoEntry: false })?.isFile()) {
          next();
          return;
        }
        const extension = file.split(".").pop() ?? "";
        response.setHeader("Content-Type", CONTENT_TYPES[extension] ?? "application/octet-stream");
        response.end(readFileSync(file));
      });
    },
    generateBundle() {
      const listings = listPacks(packsFolder);
      this.emitFile({
        type: "asset",
        fileName: "packs/index.json",
        source: JSON.stringify(listings),
      });
      for (const pack of listings) {
        for (const file of pack.files) {
          this.emitFile({
            type: "asset",
            fileName: `packs/${pack.id}/${file}`,
            source: readFileSync(join(packsFolder, pack.id, file)),
          });
        }
      }
    },
  };
}
