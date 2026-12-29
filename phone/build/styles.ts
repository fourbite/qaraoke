import isPseudoClass from "@csstools/postcss-is-pseudo-class"
import { Features, transform } from "lightningcss"
import postcss from "postcss"

const version = (major: number, minor = 0) => (major << 16) | (minor << 8)
const targets = {
  chrome: version(87),
  ios_saf: version(14),
  safari: version(14),
}

/** The styles as browsers of the end of 2020 can read them. Tailwind itself is made for those of 2023. */
export function styles(css: string): string {
  const flat = transform({
    filename: "page.css",
    code: Buffer.from(css),
    include: Features.Nesting,
  })
  const root = postcss.parse(flat.code.toString())
  // They skip what is in a layer. Tailwind writes the layers in the order in which they count, so without them the
  // later rule still wins.
  root.walkAtRules("layer", (layer) => {
    layer.replaceWith(layer.nodes ?? [])
  })
  // Chrome skips a rule with one of these two before version 88. They differ only in how much they count.
  root.walkRules((rule) => {
    rule.selector = rule.selector.replaceAll(":where(", ":is(")
  })
  // Safari knows the sides one by one, and both at once only since 14.1. Thai and English go from left to right.
  root.walkDecls(/^(padding|margin)-(inline|block)$/, (both) => {
    const [first, second = first] = postcss.list.space(both.value)
    const [property, way] = both.prop.split("-")
    const sides = way === "inline" ? ["left", "right"] : ["top", "bottom"]
    both.replaceWith(
      both.clone({ prop: `${property}-${sides[0]}`, value: first }),
      both.clone({ prop: `${property}-${sides[1]}`, value: second })
    )
  })
  const plain = postcss([isPseudoClass({ preserve: false })]).process(root, {
    from: undefined,
  })
  const small = transform({
    filename: "page.css",
    code: Buffer.from(plain.css),
    minify: true,
    targets,
  })
  return small.code.toString()
}
