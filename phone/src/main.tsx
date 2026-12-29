import { StrictMode } from "react"
import { createRoot } from "react-dom/client"
import { App } from "@/app"
import { phoneKey } from "@/kept"
import { Party } from "@/party"
import { connect } from "@/server"
import { languageOf, words } from "@/words"
import "./styles.css"

const language = languageOf(navigator.language)
document.documentElement.lang = language
document.title = words[language].title

createRoot(document.getElementById("page")!).render(
  <StrictMode>
    <App party={new Party(connect(phoneKey()))} words={words[language]} />
  </StrictMode>
)
