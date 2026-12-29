//  @ts-check

import { plugin as shadcn } from "@shadcn/lint"
import { tanstackConfig } from "@tanstack/eslint-config"

export default [
  // The components are as shadcn/ui makes them, so that `shadcn add` can bring a newer one.
  {
    ignores: ["src/components/ui", "dist", "eslint.config.js"],
  },
  ...tanstackConfig,
  {
    rules: {
      "import/order": "off",
      "sort-imports": "off",
      "pnpm/json-enforce-catalog": "off",
    },
  },
  {
    // Our own classes only place things. How a part looks comes from its variants and from the theme.
    files: ["src/**/*.tsx"],
    plugins: { shadcn },
    rules: {
      "shadcn/no-restyle": [
        "error",
        {
          allow: ["layout"],
          contracts: [
            // It cuts a text that has to be read in full.
            {
              pattern: "^Item(Title|Description)$",
              allow: ["layout", "line-clamp-none", "wrap-anywhere"],
            },
            // On a small phone with large text, its own space leaves none for the words.
            { pattern: "^Empty$", allow: ["layout", "p-4"] },
          ],
        },
      ],
      "shadcn/no-raw-colors": "error",
      "shadcn/no-arbitrary-values": "error",
      "shadcn/no-inline-styles": "error",
      "shadcn/no-unknown-classes": "error",
      "shadcn/require-static-classes": "error",
    },
  },
]
