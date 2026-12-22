import js from "@eslint/js";
import svelte from "eslint-plugin-svelte";
import { defineConfig, globalIgnores } from "eslint/config";
import ts from "typescript-eslint";

import svelteConfig from "./svelte.config.js";

const maxLines = (max) => ["error", { max, skipBlankLines: true, skipComments: true }];

export default defineConfig(
  globalIgnores([".svelte-kit/", "build/", "src-tauri/", "static/"]),
  js.configs.recommended,
  ts.configs.recommended,
  svelte.configs.recommended,
  {
    linterOptions: { reportUnusedDisableDirectives: "error" },
    languageOptions: {
      parserOptions: {
        projectService: { allowDefaultProject: ["eslint.config.js", "knip.config.js", "svelte.config.js"] },
        tsconfigRootDir: import.meta.dirname,
        extraFileExtensions: [".svelte"],
      },
    },
    rules: {
      "no-undef": "off", // svelte-check reports undefined names, and it knows the browser's.
      "@typescript-eslint/no-floating-promises": "error",
      "@typescript-eslint/no-misused-promises": "error",
      // As `noUnusedParameters`; `const { key: _dropped, ...rest }` copies a record without a key.
      "@typescript-eslint/no-unused-vars": ["error", { argsIgnorePattern: "^_", ignoreRestSiblings: true }],
      complexity: ["error", 20],
      "max-lines": maxLines(800),
    },
  },
  {
    files: ["**/*.svelte", "**/*.svelte.ts"],
    languageOptions: { parserOptions: { parser: ts.parser, svelteConfig } },
  },
  {
    // One typed call per command of the app. Issue #10 splits it by domain and removes this exception.
    files: ["src/lib/api.ts"],
    rules: { "max-lines": maxLines(1000) },
  },
);
