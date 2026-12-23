import { readFileSync } from "node:fs";
export default {
  plugins: [
    {
      name: "inline-locale",
      transformIndexHtml(html: string) {
        return html.replace(
          "/*LOCALE*/",
          readFileSync(new URL("./locale.js", import.meta.url), "utf8"),
        );
      },
    },
  ],
  base: "./",
  build: {
    rollupOptions: {
      output: { entryFileNames: "app.js", assetFileNames: "app.[ext]" },
    },
  },
};
