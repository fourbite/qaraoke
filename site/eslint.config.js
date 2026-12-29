//  @ts-check

import { plugin as shadcn } from "@shadcn/lint"
import { tanstackConfig } from "@tanstack/eslint-config"

export default [
  // The components are as shadcn/ui makes them, so that `shadcn add` can bring a newer one.
  {
    ignores: [
      "src/components/ui",
      "src/routeTree.gen.ts",
      "dist",
      "eslint.config.js",
    ],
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
            // Both cut or widen a text that has to be read in full.
            {
              pattern: "^ItemDescription$",
              allow: ["layout", "line-clamp-none"],
            },
            // The keys are what a step is about, and as large as its words.
            { pattern: "^Kbd$", allow: ["layout", "px-2.5", "text-base"] },
            { pattern: "^TableCell$", allow: ["layout", "whitespace-normal"] },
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
