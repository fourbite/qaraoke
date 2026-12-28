import { fileURLToPath } from "node:url"
import { problemsOf } from "./pages.ts"

const site = fileURLToPath(new URL("../dist/client", import.meta.url))
const repository = fileURLToPath(new URL("../..", import.meta.url))
const problems = problemsOf(site, repository)

for (const problem of problems) console.error(problem)
if (problems.length > 0) process.exit(1)
console.log("Every link, picture and anchor of the page is there.")
