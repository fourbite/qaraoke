import { readFileSync } from "node:fs"
import { dirname, posix, relative, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import type { Program } from "estree"
import { valueToEstree } from "estree-util-value-to-estree"
import type { Element, Root } from "hast"
import { toString } from "hast-util-to-string"
import type { MdxJsxAttribute, MdxJsxFlowElementHast } from "mdast-util-mdx-jsx"
import type { MdxjsEsmHast } from "mdast-util-mdxjs-esm"
import { visit } from "unist-util-visit"
import type { VFile } from "vfile"
import { documentUrl, paths } from "../src/links.ts"

const repository = fileURLToPath(new URL("../..", import.meta.url))

const pages: Partial<Record<string, string>> = {
  "docs/guide/th.md": paths.guide.th,
  "docs/guide/en.md": paths.guide.en,
}

/** Where a link between two documents of the repository leads on the page. */
export function linkFrom(document: string, href: string) {
  if (/^(#|[a-z]+:)/.test(href)) return href
  const [path, anchor] = href.split("#")
  const target = posix.join(posix.dirname(document), path)
  return (pages[target] ?? documentUrl(target)) + (anchor ? `#${anchor}` : "")
}

/** The size of a PNG, which stands at the start of the file. With it, nothing moves when a picture arrives. */
export function sizeOfPng(file: Uint8Array) {
  const view = new DataView(file.buffer, file.byteOffset, file.byteLength)
  if (view.getUint32(0) !== 0x89504e47) throw new Error("Not a PNG")
  return { width: view.getUint32(16), height: view.getUint32(20) }
}

function code(body: Program["body"], value = ""): MdxjsEsmHast {
  const estree: Program = { type: "Program", sourceType: "module", body }
  return { type: "mdxjsEsm", value, data: { estree } }
}

function importOf(name: string, source: string) {
  return code([
    {
      type: "ImportDeclaration",
      attributes: [],
      source: { type: "Literal", value: source },
      specifiers: [
        {
          type: "ImportDefaultSpecifier",
          local: { type: "Identifier", name },
        },
      ],
    },
  ])
}

function exportOf(name: string, value: unknown) {
  return code([
    {
      type: "ExportNamedDeclaration",
      attributes: [],
      specifiers: [],
      source: null,
      declaration: {
        type: "VariableDeclaration",
        kind: "const",
        declarations: [
          {
            type: "VariableDeclarator",
            id: { type: "Identifier", name },
            init: valueToEstree(value),
          },
        ],
      },
    },
  ])
}

function picture(
  name: string,
  alt: string,
  size: { width: number; height: number }
): MdxJsxFlowElementHast {
  const estree: Program = {
    type: "Program",
    sourceType: "module",
    body: [
      {
        type: "ExpressionStatement",
        expression: { type: "Identifier", name },
      },
    ],
  }
  const given = Object.entries({
    alt,
    width: String(size.width),
    height: String(size.height),
    loading: "lazy",
  }).map(([key, value]): MdxJsxAttribute => ({
    type: "mdxJsxAttribute",
    name: key,
    value,
  }))
  return {
    type: "mdxJsxFlowElement",
    name: "img",
    attributes: [
      {
        type: "mdxJsxAttribute",
        name: "src",
        value: {
          type: "mdxJsxAttributeValueExpression",
          value: name,
          data: { estree },
        },
      },
      ...given,
    ],
    children: [],
  }
}

/** Makes the guide a part of the page: its links, its pictures as files of the page, and its contents. */
export function guide() {
  return (tree: Root, file: VFile) => {
    const document = relative(repository, file.path)
    const imports: Array<MdxjsEsmHast> = []
    const contents: Array<{ id: string; text: string }> = []

    visit(tree, "element", (node: Element, index, parent) => {
      const { href, src, alt, id } = node.properties
      if (node.tagName === "a") {
        node.properties.href = linkFrom(document, String(href))
      }
      if (node.tagName === "h2") {
        contents.push({ id: String(id), text: toString(node) })
      }
      if (node.tagName === "img" && parent && index !== undefined) {
        const source = String(src)
        const png = resolve(dirname(file.path), source)
        const name = `picture${imports.length}`
        imports.push(importOf(name, source))
        parent.children[index] = picture(
          name,
          String(alt),
          sizeOfPng(readFileSync(png))
        )
      }
    })

    tree.children.unshift(...imports, exportOf("contents", contents))
  }
}
