import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";
import solid from "vite-plugin-solid";

export default defineConfig({
  clearScreen: false,
  plugins: [tailwindcss(), solid()],
  server: {
    port: 1420,
    strictPort: true,
    proxy: {
      "/__mock": {
        target: "http://127.0.0.1:1421",
        rewrite: (path) => path.replace(/^\/__mock/u, ""),
      },
    },
    watch: {
      ignored: ["**/src-tauri/**", "**/crates/**", "**/target/**"],
    },
  },
  build: {
    target: "es2022",
    rolldownOptions: {
      input: {
        main: "index.html",
      },
    },
  },
});
