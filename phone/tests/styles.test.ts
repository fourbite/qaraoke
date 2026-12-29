import { expect, test } from "vitest"
import { styles } from "../build/styles"

test("browsers of 2020 can read the styles", () => {
  const made = styles(`
    @layer base, utilities;
    @layer base { button { color: red } *, ::backdrop { --a: 1 } }
    @layer utilities {
      .a { &:where([data-open]) { inset: 0; padding-inline: calc(var(--b) * 2) } }
      .b:is(:where(.group)[data-c] *) { color: oklch(0.5 0.1 200) }
    }`)
  for (const newer of ["@layer", ":where", ":is(", "inset", "inline", "&"]) {
    expect(made).not.toContain(newer)
  }
  expect(made).toMatch(/^button{color:red}/)
  expect(made).toContain(";top:0;bottom:0;left:0;right:0}")
  expect(made).toContain("padding-left:calc(var(--b) * 2)")
  expect(made).toContain("padding-right:calc(var(--b) * 2)")
  expect(made).toContain(".group[data-c] .b{color:#")
  // One that a browser does not know must not take the other one with it.
  expect(made).toContain("*{--a:1}")
})
