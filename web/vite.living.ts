export default {
  build: {
    emptyOutDir: false,
    lib: {
      entry: "src/living.ts",
      name: "Living",
      formats: ["iife"],
      fileName: () => "living.js",
    },
  },
};
