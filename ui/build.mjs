import {build} from "esbuild"
import {copyFile} from "node:fs/promises"
await build({entryPoints:["src/main.tsx"],bundle:true,minify:true,format:"esm",outfile:"dist/app.js",target:"es2022"})
await copyFile("index.html","dist/index.html")
