import { configDefaults, defineConfig } from "vitest/config";

// Vitest reads its configuration from a default export. The browser journeys run apart.
export default defineConfig({
  test: { exclude: [...configDefaults.exclude, "apps/e2e/**"] },
});
